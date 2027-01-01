use crate::content::localization::Params;
use crate::modules::game_wired::controls::{Delay, DelayMode};
use crate::modules::game_wired::editor::Editor;
use crate::modules::game_wired::elements::custom::{Captured, Request};
use crate::modules::game_wired::form::{Block, Control, ControlId, Form, HeaderOption, Section, TitleSource};
use crate::modules::game_wired::neighborhood::{DrawMode, Floor, FloorDrawing, Size};
use crate::modules::game_wired::sources;
use crate::modules::game_wired::trax::SoundPack;
use crate::wired::setup::{Field, FieldChange, FieldValue};

const MOST_OPTIONS: usize = 400;
const LONGEST_FIGURE: usize = 1000;
const AREA_TITLE: &str = "wiredfurni.params.area_selection";

type Texts<'a> = &'a dyn Fn(&str) -> Option<String>;

struct Reader<'a> {
    form: &'a Form,
    texts: Texts<'a>,
    enabled: Vec<ControlId>,
    titled: Vec<(ControlId, String)>,
}

fn plain(text: &str) -> String {
    let mut inside = false;
    let kept = text.chars().filter(|letter| {
        match letter {
            '<' => inside = true,
            '>' if inside => {
                inside = false;
                return false;
            }
            _ => {}
        }
        !inside
    });
    kept.collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Reader<'_> {
    fn text(&self, caption: &crate::modules::game_wired::form::Caption) -> String {
        plain(&caption.localized(&self.texts))
    }

    fn title(&self, section: &Section) -> String {
        match &section.title {
            TitleSource::Fixed(caption) => self.text(caption),
            TitleSource::Slider(id) => self.form.slider(*id).map_or_else(String::new, |slider| {
                let text = (self.texts)(&slider.key).unwrap_or_default();
                plain(&text.fill_param(&slider.param, &slider.converter.to_string(slider.value())))
            }),
        }
    }

    fn add(&mut self, id: ControlId, title: &str) {
        if self.enabled.contains(&id) && !self.titled.iter().any(|(known, _)| *known == id) {
            self.titled.push((id, title.to_owned()));
        }
    }

    fn walk(&mut self, block: &Block, title: &str) {
        match block {
            Block::Header { sources, .. } => sources.iter().for_each(|id| self.add(*id, title)),
            Block::Section(section) => {
                let own = self.title(section);
                let own = if own.is_empty() { title } else { &own };
                for option in section.left.iter().chain(&section.right) {
                    if let HeaderOption::Number(id) | HeaderOption::SourceType(id) | HeaderOption::Fill(id) = option {
                        self.add(*id, own);
                    }
                }
                self.walk(&section.child, own);
            }
            Block::List(list) => list.items.iter().for_each(|item| self.walk(item, title)),
            Block::Columns(blocks) => blocks.iter().for_each(|item| self.walk(item, title)),
            Block::Advanced(advanced) => advanced.items.iter().for_each(|item| self.walk(item, title)),
            Block::Center(child) | Block::Bordered(child) | Block::Right(child) => self.walk(child, title),
            Block::Padded(padded) => self.walk(&padded.child, title),
            Block::Control(id) => {
                self.add(*id, title);
                let form = self.form;
                if let Some(Control::Container(child)) = form.control(*id) {
                    self.walk(child, title);
                }
                if let Some(radio) = form.radio(*id) {
                    for item in &radio.items {
                        let own = self.text(&item.caption);
                        let own = if own.is_empty() { title.to_owned() } else { own };
                        item.under.iter().chain(&item.beside).for_each(|child| self.walk(child, &own));
                    }
                }
                if let Some(checks) = form.checks(*id) {
                    for (at, (_, caption)) in checks.options.iter().enumerate() {
                        let own = self.text(caption);
                        let own = if own.is_empty() { title.to_owned() } else { own };
                        checks.under[at].iter().chain(&checks.beside[at]).for_each(|child| self.walk(child, &own));
                    }
                }
            }
            _ => {}
        }
    }
}

fn names<'v>(variables: impl Iterator<Item = &'v proto::messages::WiredVariable>) -> Vec<String> {
    variables.take(MOST_OPTIONS).map(|variable| variable.name.clone()).collect()
}

fn source_name(target: i32, texts: Texts) -> String {
    let name = sources::type_name(target);
    texts(&format!("wiredfurni.params.sources.{name}")).map_or_else(|| name.to_owned(), |text| plain(&text))
}

fn tiles_of(drawing: &FloorDrawing) -> Vec<(i32, i32)> {
    let reach = -Size::Big.radius()..=Size::Big.radius();
    let all = reach.clone().flat_map(|y| reach.clone().map(move |x| (x, y)));
    all.filter(|tile| drawing.floor().is_occupied(*tile)).collect()
}

fn packs(form: &Form) -> Option<(ControlId, &[SoundPack])> {
    form.controls.iter().enumerate().find_map(|(at, control)| match control {
        Control::Packs(grid) => Some((ControlId(at), &*grid.packs)),
        _ => None,
    })
}

fn value(editor: &Editor, id: ControlId, texts: Texts) -> Option<FieldValue> {
    let form = &editor.form;
    let text = |caption: &crate::modules::game_wired::form::Caption| plain(&caption.localized(&texts));
    Some(match form.control(id)? {
        Control::Radio(radio) => FieldValue::Choice {
            options: radio
                .items
                .iter()
                .map(|item| item.icon.filter(|_| text(&item.caption).is_empty()).map_or_else(|| text(&item.caption), str::to_owned))
                .collect(),
            chosen: radio.items.iter().position(|item| item.id == radio.selected),
        },
        Control::Dropdown(dropdown) if !dropdown.disabled => FieldValue::Choice {
            options: dropdown.options.iter().take(MOST_OPTIONS).map(|option| text(&option.caption)).collect(),
            chosen: dropdown.options.iter().position(|option| option.id == dropdown.selected),
        },
        Control::Checks(checks) => FieldValue::Marks {
            options: checks.options.iter().zip(&checks.selected).map(|((_, caption), on)| (text(caption), *on)).collect(),
        },
        Control::Slider(slider) => FieldValue::Number {
            text: slider.converter.to_string(slider.value()),
            least: slider.converter.to_string(slider.bar.min),
            most: slider.converter.to_string(slider.bar.max),
        },
        Control::Delay(delay) => FieldValue::Number { text: delay.number.text.clone(), least: "0".to_owned(), most: "60".to_owned() },
        Control::Number(number) => {
            let (least, most) = number.range();
            FieldValue::Number { text: number.text.clone(), least, most }
        }
        Control::Input(input) if !input.disabled && !input.readonly => {
            FieldValue::Text { text: if input.area.is_some() { input.area_text() } else { input.text.clone() }, longest: input.max_chars }
        }
        Control::Variable(picker) => FieldValue::Variable {
            name: picker.chosen().map(|variable| variable.name.clone()).unwrap_or_default(),
            options: names(picker.eligible()),
        },
        Control::Value(value) => FieldValue::NumberOrVariable { text: value.text().to_owned(), options: names(value.picker.eligible()) },
        Control::SourceType(types) => FieldValue::Choice {
            options: types.options.iter().map(|target| source_name(*target, texts)).collect(),
            chosen: types.options.iter().position(|target| *target == types.selected),
        },
        Control::Source(source) if !source.disabled => {
            let (options, chosen) = editor.source_options(id)?;
            FieldValue::Choice { options: options.iter().map(&text).collect(), chosen }
        }
        Control::Palette(palette) => FieldValue::Choice {
            options: palette.colors.iter().map(|color| format!("#{:06x}", color & 0xFF_FFFF)).collect(),
            chosen: palette.colors.iter().position(|color| *color == palette.color),
        },
        Control::Hierarchy(hierarchy) if !hierarchy.disabled && !hierarchy.options.is_empty() => {
            let leaves = hierarchy.leaves();
            FieldValue::Choice {
                options: leaves.iter().map(|(label, _)| text(label)).collect(),
                chosen: leaves.iter().position(|(_, value)| *value == hierarchy.value),
            }
        }
        Control::Floor(drawing) => FieldValue::Tiles { tiles: tiles_of(drawing), reach: Size::Big.radius() },
        Control::Avatar(avatar) => FieldValue::Text { text: avatar.figure.clone(), longest: LONGEST_FIGURE },
        Control::PackIcon(pack) => {
            let (_, packs) = packs(form)?;
            FieldValue::Choice {
                options: packs.iter().map(|pack| text(&pack.name)).collect(),
                chosen: packs.iter().position(|known| known.id == *pack),
            }
        }
        _ => return None,
    })
}

pub fn read(editor: &Editor, texts: Texts) -> Vec<Field> {
    let form = &editor.form;
    let mut reader = Reader { form, texts, enabled: form.enabled_controls(), titled: Vec::new() };
    let detached = form.detached.iter().filter(|detached| detached.visible).flat_map(|detached| &detached.blocks);
    form.blocks.iter().chain(detached).for_each(|block| reader.walk(block, ""));
    let field = |(id, title): (ControlId, String)| Some(Field { number: id.0, title, value: value(editor, id, texts)? });
    let mut fields: Vec<Field> = reader.titled.into_iter().filter_map(field).collect();
    if let Some((id, area)) = editor.element.area() {
        let title = texts(AREA_TITLE).map_or_else(|| AREA_TITLE.to_owned(), |text| plain(&text));
        let area = Some(area).filter(|area| area.width > 0 && area.length > 0);
        fields.push(Field { number: id.0, title, value: FieldValue::Area(area) });
    }
    fields
}

fn wait(delay: &mut Delay, text: &str) {
    let halves = text.replace(',', ".").parse::<f64>().map(|seconds| seconds * 2.0);
    delay.set_mode(if halves.is_ok_and(|halves| halves.fract() != 0.0) { DelayMode::Precise } else { DelayMode::Standard });
    delay.typed(text);
}

fn write(control: &mut Control, change: &FieldChange) -> Result<(), String> {
    let missing = |at: usize, most: usize| format!("there is no option {}: there are {most}", at + 1);
    match (control, change) {
        (Control::Radio(radio), FieldChange::Choose(at)) => {
            let item = radio.items.get(*at).ok_or_else(|| missing(*at, radio.items.len()))?;
            if item.disabled {
                return Err("that option cannot be chosen now".to_owned());
            }
            let id = item.id;
            radio.select(id);
        }
        (Control::Dropdown(dropdown), FieldChange::Choose(at)) => {
            let option = dropdown.options.get(*at).ok_or_else(|| missing(*at, dropdown.options.len()))?;
            (dropdown.selected, dropdown.advanced_shown) = (option.id, dropdown.advanced_shown || option.advanced);
        }
        (Control::SourceType(types), FieldChange::Choose(at)) => {
            let option = *types.options.get(*at).ok_or_else(|| missing(*at, types.options.len()))?;
            types.select(option);
        }
        (Control::Palette(palette), FieldChange::Choose(at)) => {
            if !palette.select(*at) {
                return Err(missing(*at, palette.colors.len()));
            }
        }
        (Control::Checks(checks), FieldChange::Mark(at, is_on)) => {
            let id = checks.options.get(*at).map(|(id, _)| *id).ok_or_else(|| missing(*at, checks.options.len()))?;
            if checks.is_disabled(id) {
                return Err("that box cannot be marked now".to_owned());
            }
            checks.set(id, *is_on);
            checks.last_toggled = Some(id);
        }
        (Control::Slider(slider), FieldChange::Write(text)) => {
            let steps = (slider.bar.min..=slider.bar.max).find(|value| slider.converter.to_string(*value) == text.trim());
            slider.set_value(steps.ok_or_else(|| format!("it has to be a number of its scale, and not `{text}`"))?);
        }
        (Control::Delay(delay), FieldChange::Write(text)) => wait(delay, text),
        (Control::Number(number), FieldChange::Write(text)) => {
            number.edit(text);
            if number.invalid.is_some() {
                return Err(format!("`{text}` is not a number it accepts"));
            }
        }
        (Control::Input(input), FieldChange::Write(text)) => {
            if input.area.is_some() {
                input.set_area(text)
            } else {
                input.type_text(text)
            }
        }
        (Control::Variable(picker), FieldChange::Write(name)) => {
            let found = picker.eligible().find(|variable| variable.name.eq_ignore_ascii_case(name)).cloned();
            if found.is_none() && !name.is_empty() {
                return Err(format!("there is no variable called `{name}` that it accepts"));
            }
            picker.select_silently(found);
        }
        (Control::Value(value), FieldChange::Write(text)) => value.typed(text),
        (Control::Hierarchy(hierarchy), FieldChange::Choose(at)) => {
            let leaves = hierarchy.leaves();
            let (_, value) = leaves.get(*at).ok_or_else(|| missing(*at, leaves.len()))?;
            hierarchy.select(value);
        }
        (Control::Floor(drawing), FieldChange::Tiles(tiles)) => {
            let reach = -Size::Big.radius()..=Size::Big.radius();
            if let Some((x, y)) = tiles.iter().find(|(x, y)| !reach.contains(x) || !reach.contains(y)) {
                return Err(format!("{x},{y} is too far: {} tiles at most to each side", Size::Big.radius()));
            }
            let mut floor = Floor::default();
            tiles.iter().for_each(|tile| floor.set(*tile, true));
            drawing.set_mode(DrawMode::Add);
            drawing.open(floor, drawing.size());
        }
        _ => return Err("it takes another kind of value".to_owned()),
    }
    Ok(())
}

pub fn change(editor: &mut Editor, number: usize, change: &FieldChange) -> Result<Option<String>, String> {
    let id = ControlId(number);
    if editor.element.area().is_some_and(|(own, _)| own == id) {
        let FieldChange::Area(area) = change else { return Err("it takes an area".to_owned()) };
        editor.element.captured(&mut editor.form, Captured::Area(area.unwrap_or_default()));
        return Ok(None);
    }
    if !editor.form.enabled_controls().contains(&id) {
        return Err("it has no such field now: another choice shows it".to_owned());
    }
    if editor.form.source(id).is_some() {
        let FieldChange::Choose(at) = change else { return Err("it takes the number of an option".to_owned()) };
        return if editor.choose_source(id, *at) { Ok(None) } else { Err(format!("there is no option {}", at + 1)) };
    }
    if let (Some(Control::Avatar(_)), FieldChange::Write(figure)) = (editor.form.control(id), change) {
        editor.element.captured(&mut editor.form, Captured::Figure(figure.clone()));
        return Ok(None);
    }
    let mut changed = id;
    if let (Some(Control::PackIcon(_)), FieldChange::Choose(at)) = (editor.form.control(id), change) {
        let (grid, packs) = packs(&editor.form).ok_or("it has no sounds to choose from")?;
        let pack = packs.get(*at).ok_or_else(|| format!("there is no option {}: there are {}", at + 1, packs.len()))?.id;
        if let Some(Control::Packs(grid)) = editor.form.control_mut(grid) {
            grid.picked = Some(pack);
        }
        changed = grid;
    } else {
        write(editor.form.control_mut(id).ok_or("it has no such field")?, change)?;
    }
    let request = editor.element.changed(&mut editor.form, Some(changed));
    if editor.form.source_types(id).is_some() {
        editor.retype_source(id);
    }
    editor.refresh_sources();
    Ok(match request {
        Request::Alert { body, .. } | Request::Confirm { body, .. } => Some(body.to_owned()),
        _ => None,
    })
}
