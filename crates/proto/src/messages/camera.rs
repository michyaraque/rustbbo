use super::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InitCamera {
    pub credit_price: i32,
    pub ducket_price: i32,
    pub publish_ducket_price: i32,
}

impl InitCamera {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (credit_price, ducket_price) = (r.int()?, r.int()?);
        let publish_ducket_price = if r.remaining() > 0 { r.int()? } else { 0 };
        Ok(Self { credit_price, ducket_price, publish_ducket_price })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.credit_price).int(self.ducket_price).int(self.publish_ducket_price);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CameraPublishStatus {
    Published { extra_data_id: Option<String> },
    Wait { seconds: i32 },
}

impl CameraPublishStatus {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (ok, seconds) = (r.bool()?, r.int()?);
        if !ok {
            return Ok(Self::Wait { seconds });
        }
        let extra_data_id = if r.remaining() > 0 { Some(r.string()?) } else { None };
        Ok(Self::Published { extra_data_id })
    }

    pub fn write(&self, w: &mut Writer) {
        match self {
            Self::Published { extra_data_id } => {
                w.bool(true).int(0);
                if let Some(id) = extra_data_id {
                    w.str(id);
                }
            }
            Self::Wait { seconds } => {
                w.bool(false).int(*seconds);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompetitionStatus {
    Submitted,
    Rejected { reason: String },
}

impl CompetitionStatus {
    pub const TOO_MANY_SUBMITS: &'static str = "too-many-submits";
    pub const EMAIL_NOT_VERIFIED: &'static str = "email-not-verified";

    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (ok, reason) = (r.bool()?, r.string()?);
        Ok(if ok { Self::Submitted } else { Self::Rejected { reason } })
    }

    pub fn write(&self, w: &mut Writer) {
        match self {
            Self::Submitted => w.bool(true).str(""),
            Self::Rejected { reason } => w.bool(false).str(reason),
        };
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThumbnailStatus {
    Saved,
    RenderLimitHit,
    Failed,
}

impl ThumbnailStatus {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        if r.remaining() == 0 {
            return Ok(Self::Saved);
        }
        Ok(match (r.bool()?, r.bool()?) {
            (true, _) => Self::Saved,
            (false, true) => Self::RenderLimitHit,
            (false, false) => Self::Failed,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.bool(*self == Self::Saved).bool(*self == Self::RenderLimitHit);
    }
}

macro_rules! empty_message {
    ($($ty:ident),* $(,)?) => {$(
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct $ty;

        impl Outgoing for $ty {
            const NAME: &'static str = stringify!($ty);
            fn write(&self, _: &mut Writer) {}
        }
    )*};
}

empty_message!(RequestCameraConfiguration, PurchasePhoto, PublishPhoto, PhotoCompetition);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallForHelpFromPhoto {
    pub extra_data_id: String,
    pub room_id: i32,
    pub reported_user_id: i32,
    pub topic_id: i32,
    pub room_object_id: i32,
    pub reporter_name: String,
    pub reporter_email: String,
}

impl CallForHelpFromPhoto {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            extra_data_id: r.string()?,
            room_id: r.int()?,
            reported_user_id: r.int()?,
            topic_id: r.int()?,
            room_object_id: r.int()?,
            reporter_name: r.string()?,
            reporter_email: r.string()?,
        })
    }
}

impl Outgoing for CallForHelpFromPhoto {
    const NAME: &'static str = "CallForHelpFromPhoto";
    fn write(&self, w: &mut Writer) {
        w.str(&self.extra_data_id).int(self.room_id).int(self.reported_user_id).int(self.topic_id);
        w.int(self.room_object_id).str(&self.reporter_name).str(&self.reporter_email);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    #[test]
    fn camera_prices_default_the_publish_price() {
        let prices = InitCamera { credit_price: 2, ducket_price: 0, publish_ducket_price: 10 };
        assert_eq!(InitCamera::parse(&mut Reader::new(&body(|w| prices.write(w)))).unwrap(), prices);
        let short = body(|w| {
            w.int(2).int(1);
        });
        assert_eq!(InitCamera::parse(&mut Reader::new(&short)).unwrap().publish_ducket_price, 0);
    }

    #[test]
    fn statuses_round_trip() {
        for status in [
            CameraPublishStatus::Published { extra_data_id: Some("photo-1".into()) },
            CameraPublishStatus::Published { extra_data_id: None },
            CameraPublishStatus::Wait { seconds: 95 },
        ] {
            assert_eq!(CameraPublishStatus::parse(&mut Reader::new(&body(|w| status.write(w)))).unwrap(), status);
        }
        for status in [CompetitionStatus::Submitted, CompetitionStatus::Rejected { reason: CompetitionStatus::TOO_MANY_SUBMITS.into() }] {
            assert_eq!(CompetitionStatus::parse(&mut Reader::new(&body(|w| status.write(w)))).unwrap(), status);
        }
        for status in [ThumbnailStatus::Saved, ThumbnailStatus::RenderLimitHit, ThumbnailStatus::Failed] {
            assert_eq!(ThumbnailStatus::parse(&mut Reader::new(&body(|w| status.write(w)))).unwrap(), status);
        }
        assert_eq!(ThumbnailStatus::parse(&mut Reader::new(&[])).unwrap(), ThumbnailStatus::Saved);
    }

    #[test]
    fn photo_reports_round_trip() {
        let report = CallForHelpFromPhoto {
            extra_data_id: "photo-1".into(),
            room_id: 4,
            reported_user_id: 12,
            topic_id: 3,
            room_object_id: 88,
            reporter_name: String::new(),
            reporter_email: String::new(),
        };
        assert_eq!(CallForHelpFromPhoto::parse(&mut Reader::new(&body(|w| report.write(w)))).unwrap(), report);
    }
}
