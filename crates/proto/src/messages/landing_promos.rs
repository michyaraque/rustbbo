use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExpiringCatalogPage {
    pub name: String,
    pub seconds_left: i32,
    pub image: String,
}

impl ExpiringCatalogPage {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { name: r.string()?, seconds_left: r.int()?, image: r.string()? })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NextLimitedOffer {
    pub appears_in_seconds: i32,
    pub page_id: i32,
    pub offer_id: i32,
    pub product: String,
}

impl NextLimitedOffer {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { appears_in_seconds: r.int()?, page_id: r.int()?, offer_id: r.int()?, product: r.string()? })
    }

    pub fn is_on_sale(&self) -> bool {
        self.page_id >= 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArticleLink {
    Web(String),
    Client(String),
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromoArticle {
    pub id: i32,
    pub title: String,
    pub body: String,
    pub button: String,
    pub link: ArticleLink,
    pub image: String,
}

const WEB_LINK: i32 = 0;
const CLIENT_LINK: i32 = 1;
const NO_LINK: i32 = 2;

impl PromoArticle {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let (id, title, body, button) = (r.int()?, r.string()?, r.string()?, r.string()?);
        let (kind, content) = (r.int()?, r.string()?);
        let link = match kind {
            WEB_LINK => ArticleLink::Web(content),
            CLIENT_LINK => ArticleLink::Client(content),
            _ => ArticleLink::None,
        };
        Ok(Self { id, title, body, button, link, image: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        let (kind, content) = match &self.link {
            ArticleLink::Web(url) => (WEB_LINK, url.as_str()),
            ArticleLink::Client(link) => (CLIENT_LINK, link.as_str()),
            ArticleLink::None => (NO_LINK, ""),
        };
        w.int(self.id).str(&self.title).str(&self.body).str(&self.button).int(kind).str(content).str(&self.image);
    }
}

pub fn parse_promo_articles(r: &mut Reader) -> WireResult<Vec<PromoArticle>> {
    (0..r.int()?.max(0)).map(|_| PromoArticle::parse(r)).collect()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CompetitionEntry {
    pub submitted: bool,
    pub room_id: i32,
}

impl CompetitionEntry {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { submitted: r.bool()?, room_id: r.int()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetCatalogPageWithEarliestExpiry;

impl Outgoing for GetCatalogPageWithEarliestExpiry {
    const NAME: &'static str = "GetCatalogPageWithEarliestExpiry";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetLimitedOfferAppearingNext;

impl Outgoing for GetLimitedOfferAppearingNext {
    const NAME: &'static str = "GetLimitedOfferAppearingNext";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetPromoArticles;

impl Outgoing for GetPromoArticles {
    const NAME: &'static str = "GetPromoArticles";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetIsUserPartOfCompetition(pub String);

impl Outgoing for GetIsUserPartOfCompetition {
    const NAME: &'static str = "GetIsUserPartOfCompetition";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForwardToSubmittableRoom;

impl Outgoing for ForwardToSubmittableRoom {
    const NAME: &'static str = "ForwardToASubmittableRoom";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForwardToCompetitionRoom {
    pub goal_code: String,
    pub user_id: i32,
}

impl Outgoing for ForwardToCompetitionRoom {
    const NAME: &'static str = "ForwardToACompetitionRoom";
    fn write(&self, w: &mut Writer) {
        w.str(&self.goal_code).int(self.user_id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomNetworkOpenConnection {
    pub network_id: i32,
    pub room_id: i32,
}

impl Outgoing for RoomNetworkOpenConnection {
    const NAME: &'static str = "RoomNetworkOpenConnection";
    fn write(&self, w: &mut Writer) {
        w.int(self.network_id).int(self.room_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(write: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        write(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    #[test]
    fn articles_carry_a_web_link_a_client_link_or_none() {
        let article = |link: ArticleLink| PromoArticle {
            id: 4,
            title: "Title".into(),
            body: "Body".into(),
            button: "Go".into(),
            link,
            image: "promo.png".into(),
        };
        let articles = [
            article(ArticleLink::Web("https://news.example".into())),
            article(ArticleLink::Client("catalog/open".into())),
            article(ArticleLink::None),
        ];
        let bytes = body(|w| {
            w.int(articles.len() as i32);
            articles.iter().for_each(|article| article.write(w));
        });
        assert_eq!(parse_promo_articles(&mut Reader::new(&bytes)).unwrap(), articles);
    }

    #[test]
    fn a_limited_offer_with_a_page_is_on_sale() {
        let parse = |page: i32| {
            let bytes = body(|w| {
                w.int(60).int(page).int(9).str("lamp");
            });
            NextLimitedOffer::parse(&mut Reader::new(&bytes)).unwrap()
        };
        assert!(parse(12).is_on_sale());
        assert!(!parse(-1).is_on_sale());
        assert_eq!((parse(12).offer_id, parse(12).product.as_str()), (9, "lamp"));
    }

    #[test]
    fn expiring_pages_and_competition_entries_read_in_order() {
        let page = body(|w| {
            w.str("plants").int(30).str("plants.png");
        });
        let expected = ExpiringCatalogPage { name: "plants".into(), seconds_left: 30, image: "plants.png".into() };
        assert_eq!(ExpiringCatalogPage::parse(&mut Reader::new(&page)).unwrap(), expected);
        let entry = body(|w| {
            w.bool(true).int(5);
        });
        assert_eq!(CompetitionEntry::parse(&mut Reader::new(&entry)).unwrap(), CompetitionEntry { submitted: true, room_id: 5 });
    }
}
