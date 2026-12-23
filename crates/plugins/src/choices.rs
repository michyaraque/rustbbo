/// One of the choices of an enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub name: &'static str,
    pub description: &'static str,
}

/// An enum of the API with all its choices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choices {
    pub name: &'static str,
    pub description: &'static str,
    pub choices: &'static [Choice],
}

/// The constant with the list of an enum, for the catalogue.
macro_rules! listed {
    ($name:ident, [$($about:literal),*], $($choice:ident [$($help:literal),+]),*) => {
        impl $name {
            #[doc(hidden)]
            pub const LISTED: crate::choices::Choices = crate::choices::Choices {
                name: stringify!($name),
                description: concat!($($about),*).trim_ascii_start(),
                choices: &[$(crate::choices::Choice {
                    name: stringify!($choice),
                    description: concat!($($help),+).trim_ascii_start(),
                }),*],
            };
        }
    };
}

macro_rules! choices {
    ($(#[doc = $about:literal])* $name:ident { $($(#[doc = $help:literal])+ $choice:ident),* $(,)? }) => {
        $(#[doc = $about])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
        #[non_exhaustive]
        pub enum $name {
            $($(#[doc = $help])+ $choice),*
        }

        listed!($name, [$($about),*], $($choice [$($help),+]),*);
        impl crate::ui::Choice for $name {
            const OPTIONS: &'static [Self] = Self::ALL;

            fn label(self) -> std::borrow::Cow<'static, str> {
                crate::ui::words(self.name()).into()
            }
        }

        impl $name {
            /// Every one of them, in order.
            pub const ALL: &'static [Self] = &[$(Self::$choice),*];

            /// How it is written after the name of the enum.
            pub fn name(self) -> &'static str {
                match self { $(Self::$choice => stringify!($choice)),* }
            }

            /// What the editor shows about it.
            pub fn description(self) -> &'static str {
                match self { $(Self::$choice => concat!($($help),+).trim_ascii_start()),* }
            }
        }
    };
}

/// The first value of a list of choices.
macro_rules! starts_as {
    ($name:ident::$choice:ident) => {
        impl Default for $name {
            fn default() -> Self {
                Self::$choice
            }
        }
    };
}
