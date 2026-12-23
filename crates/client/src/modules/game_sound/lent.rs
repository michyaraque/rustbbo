use super::status::{VolumeKind, Volumes};

/// The volumes of the player, which the hotel keeps, and over them the ones that are only heard for a while.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LentVolumes {
    own: Volumes,
    lent: [Option<f32>; VolumeKind::ALL.len()],
}

impl LentVolumes {
    pub fn own(&self) -> Volumes {
        self.own
    }

    pub fn set_own(&mut self, own: Volumes) {
        self.own = own;
    }

    pub fn heard(&self) -> Volumes {
        let mut heard = self.own;
        for kind in VolumeKind::ALL {
            if let Some(level) = self.lent[kind as usize] {
                *heard.of_mut(kind) = level;
            }
        }
        heard
    }

    /// The player has moved some volumes: those are theirs from now on, and the others stay as they were.
    pub fn choose(&mut self, chosen: Volumes) {
        let heard = self.heard();
        for kind in VolumeKind::ALL.into_iter().filter(|&kind| chosen.of(kind) != heard.of(kind)) {
            *self.own.of_mut(kind) = chosen.of(kind);
            self.lent[kind as usize] = None;
        }
    }

    pub fn lend(&mut self, kind: VolumeKind, level: f32) {
        self.lent[kind as usize] = Some(level);
    }

    /// Ends a loan, unless the player ended it before. Somebody else may still want another volume.
    pub fn give_back(&mut self, kind: VolumeKind, other: Option<f32>) {
        let lent = &mut self.lent[kind as usize];
        *lent = lent.and(other);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWN: Volumes = Volumes { generic: 0.5, furni: 0.6, trax: 0.7, samples: 0.8 };

    fn lent() -> LentVolumes {
        let mut volumes = LentVolumes::default();
        volumes.set_own(OWN);
        volumes.lend(VolumeKind::Music, 0.0);
        volumes
    }

    #[test]
    fn a_lent_volume_is_heard_and_never_kept() {
        let mut volumes = lent();
        assert_eq!((volumes.heard(), volumes.own()), (Volumes { trax: 0.0, ..OWN }, OWN));
        volumes.give_back(VolumeKind::Music, Some(0.2));
        assert_eq!(volumes.heard().trax, 0.2, "somebody else still wants another one");
        volumes.give_back(VolumeKind::Music, None);
        assert_eq!(volumes.heard(), OWN);
    }

    #[test]
    fn moving_another_volume_does_not_keep_the_lent_one() {
        let mut volumes = lent();
        volumes.choose(Volumes { furni: 0.1, ..volumes.heard() });
        assert_eq!((volumes.own(), volumes.heard().trax), (Volumes { furni: 0.1, ..OWN }, 0.0));
    }

    #[test]
    fn what_the_player_moves_is_theirs_and_is_not_taken_back() {
        let mut volumes = lent();
        volumes.choose(Volumes { trax: 0.3, ..volumes.heard() });
        assert_eq!(volumes.own(), Volumes { trax: 0.3, ..OWN });
        volumes.give_back(VolumeKind::Music, Some(0.9));
        assert_eq!(volumes.heard(), volumes.own());
    }
}
