# Views: the HTML and CSS of the client

Every window, every composite control and every skin of the client is written in HTML and CSS. This guide explains
how a view is laid out, which elements, attributes and CSS properties exist, how themes and skins work, and how
views are created, converted and checked.

The HTML is a strict subset, parsed as XML: every element is closed (`<img/>`, `<input/>`), attribute values are
quoted and only the elements, attributes, selectors and properties listed here are accepted. Anything else is an
error with a message, never a silent guess.

## 1. Where views live

| What | Where |
|---|---|
| a module's windows | `crates/client/src/modules/<module>/views/<name>.html` |
| their declaration | `views/mod.rs` beside them: `pub const VIEWS: &[View] = framework::views!["name", …];` |
| registration | the module's manifest: `Manifest::new(…).views(views::VIEWS)` |
| global classes | `crates/client/src/views/classes.css` |
| themes | `crates/client/src/views/themes/{classic,illumina}.css` |
| shared components | `crates/client/src/views/components.html` |
| element table | `crates/client/src/views/skin/elements.css` |
| skins | `crates/client/src/views/skin/skins/<skin>.css` |
| composite controls | `crates/client/src/views/skin/controls/<control>.html` |

All views of all modules form one library. Windows ported from the reference are instantiated while the client
content loads (the code asks for the reference layout name, such as `habbo_window_alert_xml`, and the library
translates it to the view name `window_alert`). Windows that are seldom opened (the moderation tools, the polls, the
room queue, the crafting table) are deferred instead: their layouts are listed in `crates/client/src/content/deferred.rs`, so the converter
still checks them, but they are instantiated with `state.instantiate(name)` the first time they are shown, and a bundle
the client has not loaded yet is only downloaded when one of its images is needed. Windows of our own are created with
`state.views.window(name, ui, texts, text_cache, captions)`; `state.views.root(…)` with the same arguments returns the instantiated root before the first `arrange`, for code that reads the geometry the view declares (lists keep their declared size until they are arranged).

File names are plain snake_case: no brand, no `_xml` suffix (`AvatarEditorFrame` becomes `avatar_editor_frame`,
`habbopedia_xml` becomes `pages`). Two reference layouts that would end up with the same name are told apart in
`RENAMED` in `views/mod.rs` (the navigator's `doorbell_xml` becomes `guest_room_doorbell`, room-ui's `doorbell` stays `doorbell`).

## 2. Anatomy of a view

A view is a single-file component: the markup first, then its `<style>` block.

```html
<ui-window theme="classic" id="_alert_frame" class="absolute skin-3" title="${generic.alert.title}">
  <span id="_alert_description" class="skin-100 u-regular wrap">Alert</span>
  <ui-button-thick id="_alert_button_ok" class="skin-3" tags="OK">${generic.ok}</ui-button-thick>
</ui-window>

<style>
#_alert_frame {
  width: 300px;
  height: 165px;
  --color: #418db0ff;
}

#_alert_description {
  left: 16px;
  top: 14px;
  width: 253px;
  height: 72px;
}

#_alert_button_ok {
  left: 196px;
  top: 98px;
  width: 50px;
  height: 28px;
}
</style>
```

- One root element. Its `theme` attribute picks the theme (section 6).
- The markup says what the window contains. Classes in the markup only name global classes (section 5) or classes
  shared by several elements of the same view.
- The `<style>` block holds the geometry of every element and the look that belongs to this view only.
- Text in `${key}` form is localized. A caption that is exactly one key is replaced by its text (empty when the
  key is missing); any other text is kept as written.

## 3. Elements

Use the HTML element when one exists. The `ui-` form of an element that has an HTML equivalent is rejected
(`<ui-static-bitmap>` fails with "write `<img>` instead").

| HTML | What it is |
|---|---|
| `div`, `section`, `header`, `footer`, `main`, `nav`, `article` | container |
| `span`, `p`, `h1`…`h6`, `strong` | text |
| `label` | single-line label |
| `img src="…"` | static image from an asset of the bundles |
| `canvas` | image drawn by the code (avatars, previews, furni icons) |
| `button` | button |
| `a` | link |
| `select` with `<option>` children | drop-down menu |
| `input` | text field |
| `input type="password"` | password field |
| `input type="checkbox"` | checkbox |
| `input type="radio"` | radio button |

The widgets HTML has no equivalent for keep the `ui-` prefix, with the reference's kind name in kebab case:

| Element | What it is |
|---|---|
| `ui-window` | window frame (title bar, close button, content area) |
| `ui-border`, `ui-background`, `ui-region` | skinned box, filled box, plain hit region |
| `ui-button-thick`, `ui-container-button`, `ui-closebutton`, `ui-iconbutton`, `ui-button-group-left`/`center`/`right` | button variants |
| `ui-icon` | skinned icon |
| `ui-itemlist`, `ui-itemlist-horizontal`, `ui-itemlist-vertical`, `ui-itemgrid-vertical`, `ui-boxsizer` | lists and grids that arrange their children |
| `ui-scrollable-itemlist-vertical`, `ui-scrollable-itemgrid-vertical` | the same with a scroll bar; their list settings (`spacing`, `scale_to_fit_items`, `resize_on_item_update`, `auto_arrange_items`…) go to the inner list when the view is built, so code never repeats them there |
| `ui-scrollbar-vertical`, `ui-scrollbar-horizontal` | scroll bars |
| `ui-tab-context`, `ui-tab-selector`, `ui-tab-content`, `ui-tab-button`, `ui-tab-container-button` | tabs |
| `ui-formatted-text`, `ui-html` | rich text |
| `ui-bubble`, `ui-header`, `ui-scaler`, `ui-shape`, `ui-gradient`, `ui-selector`, `ui-selector-list`, `ui-widget`, `ui-droplist`, `ui-display-object-wrapper` | the remaining reference widgets |

A `ui-widget` names its reference widget in `widget_type`. Code that opens a view with them calls
`widgets::composite::build` on its root, which turns separators, balloons, progress indicators, countdowns, input
boxes, timestamps and avatar images into plain nodes, and `widgets::composite::settle` after every `autosize`.

The parts of a composite widget (title bar, scroll arrows, slider, tab strip) come from its control (section 7); a
view only places the widget.

## 4. Attributes

| Attribute | Meaning |
|---|---|
| `id` | the element's name, unique in the view; code finds it by this name and CSS styles it with `#id` |
| `name` | the element's name when several elements share it (rows of a list template) |
| `class` | global classes and classes shared inside the view |
| `tags` | comma-separated markers the code looks for (`OK`, `DESCRIPTION`, `_CONTENT`) |
| `params` | the reference's behaviour flags by name: `input_event_processor`, `relative_horizontal_scale_strech`, `on_resize_align_center`… (a value with no name is written in hex, `0x4000`). Without `params`, named elements and windows get `input_event_processor` |
| `hidden` | not visible |
| `disabled` | disabled state |
| `draggable` | on `ui-window`: can be dragged by its title |
| `title` | on `ui-window`: the window title; on any other element: its tooltip |
| `value` | the text of an `input` |
| `caption` | text that must keep line breaks or repeated spaces (written with `&#10;`) |
| `src` | the image of an `img` or `canvas` |
| `type` | the kind of `input` |
| `theme` | on the root: `classic` or `illumina` |
| any other attribute | a widget setting of the reference, kept with its exact name and value: `auto_size="center"`, `max_chars="32"`, `spacing="4"`, `stretched_x="true"`, `pivot_point="center"`, `badge_image:type="group"` |

The text content of an element is its caption. `<option>` children of a `select` are its items.

## 5. CSS

### Selectors

Element (`button`), class (`.wrap`), id (`#ok`), attribute (`[type=checkbox]`, `[name=row]`), any combination of
them (`input[type=checkbox].skin-3`), descendants (`footer button`), selector lists (`a, b`) and `:root` for
variables. State selectors (`:hover`, `:active`, `:disabled`, `:selected`) are reserved: states are drawn by the
skin and take no declarations.

### Cascade

The theme is a base layer, like a browser's default stylesheet: its rules never override global classes or the
view's own style. Inside each layer the most specific rule wins (id, then class and attribute, then element), and
between equals the later one wins.

### Units

Whole pixels only (`12px`, `0`), percentages for sizes, `auto`. Fractional pixels are rejected (rule 8).

### Properties

| Group | Properties |
|---|---|
| placement | `position: absolute \| relative`, `left`, `top`, `width`, `height`, `min-width`, `max-width`, `min-height`, `max-height` |
| flex layout | `display: flex \| none`, `visibility`, `flex-direction`, `gap`, `row-gap`, `column-gap`, `padding` (and sides), `margin`, `justify-content`, `align-items`, `align-self`, `flex-grow`, `flex-shrink` |
| look | `--skin-style: N` (the element's skin style, see section 7), `background-color: #rrggbbaa` (fill colour), `--color: #rrggbbaa` (tint without fill), `--background: true` (fill with the skin colour), `opacity`, `overflow: hidden \| visible`, `--dynamic-style: lifted_hover \| brightness_and_shadow_under \| button \| reward_track_item` |
| text | `--text-style: <name>` (a text style of the reference), `color: #rrggbb`, `font-family`, `font-size`, `font`, `white-space: normal \| nowrap`, `font-weight: bold \| normal`, `font-style: italic`, `text-decoration: underline`, `text-align` |
| variables | `--name: value` in `:root`, used with `var(--name)` |

`margin` also sets the margins the reference's lists and content areas use.

### Global classes

`views/classes.css` holds one class for every value of the system, so no view repeats them:

| Class | Declares |
|---|---|
| `absolute` | `position: absolute` on the root and everything inside it (every converted view) |
| `skin-N`, `skin-inherit` | `--skin-style: N` for every style of the element table |
| `u-regular`, `u-bold`, `il-heading-1`, `button-shiny-bold`, … | `--text-style` for each text style the views use |
| `wrap`, `nowrap` | `white-space` |
| `weight-bold`, `weight-normal`, `italic`, `underline` | font weight, style and decoration |
| `overflow-visible` | `overflow: visible` |
| `fill` | `--background: true` |
| `dynamic-lifted-hover`, `dynamic-brightness-and-shadow-under`, `dynamic-button`, `dynamic-reward-track-item` | `--dynamic-style` |

Combine them in the markup (`class="skin-100 u-regular wrap"`); never redeclare them in a view.

## 6. Themes

A theme maps the element kinds to skin styles through variables, so a window of our own does not need a class per
element:

```css
:root {
  --button: 101;
}

button {
  --skin-style: var(--button);
}
```

`illumina` is the default for windows of our own. `classic` keeps every style at 0, the reference's original look;
every converted view uses it and declares its styles explicitly with `skin-N` classes.

## 7. Skins and controls

How an element is drawn is decided by its kind and its skin style:

- `skin/elements.css` is the element table: one rule per kind and style, such as
  `ui-button.style-1 { --skin: skin_button_default_black; --control: window_layout_button_black; --layout: button_black; }`.
  `--skin` names the skin, `--control` the composite control, `--color` the default colour and `--state-<state>`
  overrides the skin layout and template of one state.
- `skin/skins/<skin>.css` is a sprite sheet. `state.<state>` rules pick a layout and a template for each state
  (`default`, `hovering`, `pressed`, `disabled`, `selected`). `layout.<name> .<piece>` rules place the pieces (with
  `--horizontal` and `--vertical`: `move`, `stretch`, `tiled`, `center`; `--colorize: false` keeps a piece
  untinted). `template.<name>` gives the image (`--image`) and `template.<name> .<piece>` cuts each piece out of it
  (`--source: x y width height`).
- `skin/controls/<control>.html` are the composite controls (frame, scroll bar, drop-down, tabs, buttons with a
  text label), written like any view. Their tags mark where things go: `_CONTENT` receives the element's children,
  `_TITLE` and `inherit_caption` take its caption, `_COLORIZE` takes its colour.

Only the images stay assets of the bundles. An image name may also be a piece of a sheet: the region aliases of the
bundles (`illumina_light_separator_horizontal`, `progress_disk_etched_on`) are drawn like any other image.

## 8. Shared components

`views/components.html` holds `<template id="…">` components with `<slot/>` for their content and `${param}`
placeholders filled from the attributes of the element that uses them:

```html
<template id="ui-confirm">
  <ui-window title="${title}" draggable>
    <ui-border><slot/></ui-border>
    <footer>
      <button id="ok">${generic.ok}</button>
      <button id="cancel">${generic.cancel}</button>
    </footer>
  </ui-window>
</template>
```

A view can also declare its own `<template>` components before its root.

## 9. Converted views and views of our own

**Converted views** reproduce a layout of the reference exactly: every element is absolutely positioned and sized
in the `<style>` block, flags, settings and styles are the reference's own. They are never edited by hand: they are
regenerated by the converter.

**Views of our own** are written by hand with flex layout and the theme:

```html
<ui-window theme="classic" title="${friendlist.removefriendconfirm.title}" draggable>
  <ui-border>
    <p id="remove_info">${friendlist.removefriendconfirm.userlist}</p>
  </ui-border>
  <footer>
    <ui-button-thick id="ok">${generic.ok}</ui-button-thick>
    <button id="cancel">${generic.cancel}</button>
  </footer>
</ui-window>

<style>
ui-window {
  width: 200px;
  gap: 4px;
}

footer {
  flex-direction: row;
  justify-content: space-between;
}
</style>
```

Text without a fixed size is measured with the client's own text renderer, and skinned widgets get their content
insets from their control.

## 10. The converter

`cargo run -p client --bin layout_views <inbox>` loads every layout, control, skin and the element table from the
reference bundles (through the disk cache) and checks the repository against them: views and controls node for
node, skins and the element table field for field. It lists every difference and exits with an error
when there is one.

- Layouts that are not loaded with the client content are taken from the `DEFERRED` list of
  `crates/client/src/content/deferred.rs`.
- `--update` regenerates everything for a new reference release: views in place, `skin/`, and `classes.css`. A
  layout with no view yet is written to `<inbox>`; move it to the module that uses it and add it to that module's
  `views!` list.
- `--fragment <file.xml>` converts one layout and prints it, for tests and experiments.
