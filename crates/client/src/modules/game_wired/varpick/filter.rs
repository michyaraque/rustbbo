use proto::messages::WiredVariable;

use super::super::variables as vars;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum PickFilter {
    #[default]
    Any,
    Creatable {
        held: Vec<String>,
        persisted_only: bool,
    },
    LeaderboardFilter,
    NotAlwaysAvailable,
    HasValue,
    CanWrite,
    ReadsTime,
    Sortable,
    Intercepts,
    NoExecutionContext,
    PointerAccessor,
    Capturable,
    Spawnable,
    LinkCapture,
    TextConnector,
    Valued(Box<PickFilter>),
}

impl PickFilter {
    pub fn accepts(&self, v: &WiredVariable) -> bool {
        match self {
            Self::Any => true,
            Self::Creatable { held, persisted_only } => {
                v.can_create_and_delete && !held.contains(&v.id) && (!persisted_only || vars::is_persisted(v))
            }
            Self::NotAlwaysAvailable => !v.always_available,
            Self::HasValue => v.has_value,
            Self::CanWrite => v.can_write_value,
            Self::ReadsTime => v.can_read_creation_time || v.can_read_last_update_time,
            Self::Sortable => v.has_value || v.can_read_creation_time || v.can_read_last_update_time,
            Self::Intercepts => v.can_intercept_changes && !v.requires_execution_context,
            Self::NoExecutionContext => !v.requires_execution_context,
            Self::Capturable => v.has_value && v.can_create_and_delete && v.can_write_value,
            Self::Spawnable => v.target == vars::TARGET_FURNI && v.can_create_and_delete && v.variable_type == vars::TYPE_CUSTOM,
            Self::LinkCapture => {
                v.variable_type == vars::TYPE_CUSTOM
                    && v.target == vars::TARGET_CONTEXT
                    && v.has_value
                    && v.can_create_and_delete
                    && v.can_write_value
            }
            Self::TextConnector => v.text_connector.is_some(),
            Self::PointerAccessor => {
                v.variable_type == vars::TYPE_CUSTOM && v.target == vars::TARGET_CONTEXT && v.has_value && !v.requires_execution_context
            }
            Self::LeaderboardFilter => v.target == vars::TARGET_USER && vars::is_persisted(v) && !v.requires_execution_context,
            Self::Valued(inner) => v.has_value && inner.accepts(v),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::var;
    use super::*;

    #[test]
    fn variables_already_held_can_not_be_picked() {
        let filter = PickFilter::Creatable { held: vec!["1".into()], persisted_only: false };
        assert!(!filter.accepts(&var("1", "a", 0)));
        assert!(filter.accepts(&var("2", "b", 0)));
    }
}
