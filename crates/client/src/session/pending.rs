#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackRewards {
    pub track: String,
    pub claimable: i32,
}

#[derive(Debug, Clone, Default)]
pub struct Pending {
    daily_tasks: i32,
    reward_tracks: Vec<TrackRewards>,
    forums: i32,
    group_invitations: i32,
    mini_mail: i32,
    collectibles: i32,
    revision: u32,
}

impl Pending {
    fn change<T: PartialEq>(slot: &mut T, value: T, revision: &mut u32) {
        if *slot != value {
            *slot = value;
            *revision = revision.wrapping_add(1);
        }
    }

    pub fn revision(&self) -> u32 {
        self.revision
    }

    pub fn set_daily_tasks(&mut self, count: i32) {
        Self::change(&mut self.daily_tasks, count, &mut self.revision);
    }

    pub fn set_reward_tracks(&mut self, tracks: Vec<TrackRewards>) {
        Self::change(&mut self.reward_tracks, tracks, &mut self.revision);
    }

    pub fn set_forums(&mut self, count: i32) {
        Self::change(&mut self.forums, count, &mut self.revision);
    }

    pub fn set_group_invitations(&mut self, count: i32) {
        Self::change(&mut self.group_invitations, count, &mut self.revision);
    }

    pub fn set_mini_mail(&mut self, count: i32) {
        Self::change(&mut self.mini_mail, count, &mut self.revision);
    }

    pub fn set_collectibles(&mut self, count: i32) {
        Self::change(&mut self.collectibles, count, &mut self.revision);
    }

    pub fn daily_tasks(&self) -> i32 {
        self.daily_tasks
    }

    pub fn reward_tracks(&self) -> &[TrackRewards] {
        &self.reward_tracks
    }

    pub fn forums(&self) -> i32 {
        self.forums
    }

    pub fn group_invitations(&self) -> i32 {
        self.group_invitations
    }

    pub fn mini_mail(&self) -> i32 {
        self.mini_mail
    }

    pub fn collectibles(&self) -> i32 {
        self.collectibles
    }

    pub fn me_menu(&self) -> i32 {
        self.mini_mail + self.forums + self.group_invitations + self.collectibles
    }

    pub fn progression(&self) -> i32 {
        self.daily_tasks + self.reward_tracks.iter().map(|t| t.claimable).sum::<i32>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_sum_their_menus_and_only_changes_bump_the_revision() {
        let mut pending = Pending::default();
        pending.set_forums(0);
        assert_eq!(pending.revision(), 0);
        pending.set_forums(2);
        pending.set_group_invitations(1);
        pending.set_mini_mail(4);
        pending.set_collectibles(3);
        pending.set_daily_tasks(1);
        pending.set_reward_tracks(vec![
            TrackRewards { track: "introduction".into(), claimable: 2 },
            TrackRewards { track: "spring".into(), claimable: 3 },
        ]);
        assert_eq!((pending.me_menu(), pending.progression(), pending.revision()), (10, 6, 6));
    }
}
