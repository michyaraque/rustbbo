use std::path::{Path, PathBuf};

use syn::LitStr;

use crate::spelling::distance;

pub fn find(name: &LitStr, folder: &str) -> syn::Result<PathBuf> {
    let file = name.value();
    let root = std::env::var("CARGO_MANIFEST_DIR").map_err(|_| syn::Error::new(name.span(), "the folder of the plugin is not known"))?;
    if file.contains(['/', '\\']) {
        return Err(syn::Error::new(name.span(), format!("write only the name of the file, without `{folder}/`")));
    }
    let path = PathBuf::from(root).join(folder).join(&file);
    if !path.is_file() {
        return Err(syn::Error::new(name.span(), format!("there is no {folder}/{file} in this plugin{}", closest(&path, &file))));
    }
    Ok(path)
}

fn closest(path: &Path, wanted: &str) -> String {
    let files = path.parent().and_then(|folder| std::fs::read_dir(folder).ok()).into_iter().flatten().flatten();
    let mut names: Vec<String> = files.filter_map(|file| file.file_name().into_string().ok()).collect();
    names.sort_by_key(|name| distance(name, wanted));
    names.first().map(|name| format!(", did you mean \"{name}\"?")).unwrap_or_default()
}
