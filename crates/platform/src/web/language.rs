pub fn tag() -> Option<String> {
    web_sys::window()?.navigator().language()
}
