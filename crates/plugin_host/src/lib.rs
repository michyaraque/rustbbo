#![forbid(unsafe_code)]

mod about;
mod list;
mod machine;
mod mistake;
mod package;
mod picture;
mod reason;

pub use about::{About, AboutError, Category, Texts, check_author, is_id, is_link, is_page, told};
pub use list::{Index, LIST, LIST_FORMAT, Listed, ListedPicture, is_picture_name, is_picture_of, picture_path};
pub use machine::{Engine, Fault, Machine, Turn};
pub use mistake::{MISTAKES, Matter, Mistake};
pub use package::{ABOUT, EXTENSION, FOLDERS, LARGEST_FILE, PICTURES, PROGRAM, Package, PackageError, PackedPicture};
pub use picture::{LARGEST_ICON, LARGEST_PICTURE, MOST_PICTURES, PictureError, picture_size, png_size};
pub use reason::Reason;
