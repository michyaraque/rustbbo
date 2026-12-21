use crate::wire::{Reader, WireResult};

pub fn parse_group_invitation_update_count(r: &mut Reader) -> WireResult<i32> {
    let (_change, _invitation, _group) = (r.int()?, r.int()?, r.int()?);
    r.int()
}

pub fn parse_group_invitation_action_count(r: &mut Reader) -> WireResult<Option<i32>> {
    let (_invitation, _group, _action, _result) = (r.int()?, r.int()?, r.int()?, r.int()?);
    let _handled = r.bool()?;
    if r.bool()? { r.int().map(Some) } else { Ok(None) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::Writer;

    #[test]
    fn only_results_that_carry_a_count_change_it() {
        for (present, expected) in [(true, Some(3)), (false, None)] {
            let mut bytes = Vec::new();
            let mut w = Writer::begin(&mut bytes, 1);
            w.int(1).int(2).int(1).int(0).bool(false).bool(present);
            if present {
                w.int(3);
            }
            w.bool(false);
            w.finish();
            assert_eq!(parse_group_invitation_action_count(&mut Reader::new(&bytes[6..])).unwrap(), expected);
        }
    }
}
