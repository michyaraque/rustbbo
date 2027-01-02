use plugins::color::Color;
use plugins::phrases::Phrases;
use plugins::ui::{Change, Figure, Kind, PartValue, Shape, TableLook, Widget, number_text};

#[derive(Debug, Clone)]
pub enum ControlAction {
    Fixed(Change),
    Write,
    Pick,
    Number,
    Color,
}

#[derive(Debug, Clone)]
pub struct Control {
    pub number: u32,
    pub id: u32,
    pub action: ControlAction,
    pub is_enabled: bool,
}

impl Control {
    pub fn change(&self, change: &str) -> Result<Change, String> {
        let change = change.trim();
        match &self.action {
            ControlAction::Fixed(fixed) => {
                if change.is_empty() || change.eq_ignore_ascii_case("click") || change.eq_ignore_ascii_case("press") {
                    Ok(fixed.clone())
                } else {
                    Err(format!("the control {} is pressed with click", self.number))
                }
            }
            ControlAction::Write => {
                let rest = change
                    .strip_prefix("write:")
                    .or_else(|| change.strip_prefix("write "))
                    .or_else(|| change.strip_prefix("text:"))
                    .or_else(|| change.strip_prefix("text "));
                let text = rest.unwrap_or(change).trim_start();
                if let Some(submit) = text.strip_prefix("submit:").or_else(|| text.strip_prefix("submit ")) {
                    Ok(Change::Submitted(submit.to_owned()))
                } else {
                    Ok(Change::Text(text.to_owned()))
                }
            }
            ControlAction::Pick => {
                let rest = change
                    .strip_prefix("pick:")
                    .or_else(|| change.strip_prefix("pick "))
                    .or_else(|| change.strip_prefix("choose "))
                    .unwrap_or(change)
                    .trim();
                let index = rest.parse::<u32>().map_err(|_| format!("write pick and a number for control {}", self.number))?;
                Ok(Change::Picked(index))
            }
            ControlAction::Number => {
                let rest = change
                    .strip_prefix("slide:")
                    .or_else(|| change.strip_prefix("slide "))
                    .or_else(|| change.strip_prefix("number:"))
                    .or_else(|| change.strip_prefix("number "))
                    .or_else(|| change.strip_prefix("set "))
                    .unwrap_or(change)
                    .trim();
                let value = rest.parse::<f64>().map_err(|_| format!("write a number for control {}", self.number))?;
                Ok(Change::Number(value))
            }
            ControlAction::Color => {
                let rest = change.strip_prefix("color:").or_else(|| change.strip_prefix("color ")).unwrap_or(change).trim();
                let color = Color::named(rest).ok_or_else(|| format!("write a colour name or #rrggbb for control {}", self.number))?;
                Ok(Change::Color(color))
            }
        }
    }
}

pub struct Read {
    pub text: String,
    pub controls: Vec<Control>,
}

struct Reader<'p> {
    phrases: &'p Phrases,
    lines: Vec<String>,
    controls: Vec<Control>,
}

impl<'p> Reader<'p> {
    fn line(&mut self, text: impl Into<String>) {
        let text = text.into();
        if !text.trim().is_empty() {
            self.lines.push(text);
        }
    }

    fn control(&mut self, widget: &Widget, action: ControlAction, _label: String, is_clickable: bool) -> u32 {
        if !is_clickable {
            return 0;
        }
        let number = self.controls.len() as u32 + 1;
        self.controls.push(Control { number, id: widget.id, action, is_enabled: widget.is_enabled });
        number
    }

    fn disabled(&self, widget: &Widget) -> &'static str {
        if widget.is_enabled { "" } else { " (disabled)" }
    }

    fn name_or_tip<'a>(&self, label: &'a str, widget: &'a Widget, fallback: &'a str) -> String {
        if !label.trim().is_empty() {
            return label.trim().to_owned();
        }
        if !widget.tip.trim().is_empty() {
            return widget.tip.trim().to_owned();
        }
        if !fallback.trim().is_empty() {
            return fallback.trim().to_owned();
        }
        "control".to_owned()
    }

    fn options_text(&self, options: &[String]) -> String {
        options
            .iter()
            .enumerate()
            .map(|(index, option)| format!("{index}: {}", self.phrases.say_choice(option)))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn canvas(&mut self, look: &plugins::ui::CanvasLook) {
        let mut figures: Vec<Figure> = look.figures();
        self.phrases.translate_figures(&mut figures);
        let mut texts: Vec<(i32, i32, String)> = figures
            .into_iter()
            .filter_map(|figure| match figure.shape {
                Shape::Text { text, .. } if !text.trim().is_empty() => Some((figure.at.y, figure.at.x, text)),
                _ => None,
            })
            .collect();
        texts.sort_by_key(|(y, x, _)| (*y, *x));
        for (_, _, text) in texts {
            self.line(text);
        }
    }

    fn part(&mut self, part: &plugins::ui::Part) {
        if !part.is_shown {
            return;
        }
        match &part.value {
            PartValue::Text(text) => self.line(self.phrases.say(text)),
            PartValue::Button { text, .. } => {
                let label = text.as_deref().map(|text| self.phrases.say(text)).unwrap_or_else(|| part.name.to_string());
                let fake = Widget::new(part.id, Kind::Separator);
                let mut fake = fake;
                fake.is_enabled = part.is_enabled;
                let number = self.control(&fake, ControlAction::Fixed(Change::Clicked), label.clone(), true);
                self.line(format!("[{number}] button \"{label}\"{}", if part.is_enabled { "" } else { " (disabled)" }));
            }
            PartValue::Field(value) => {
                let mut fake = Widget::new(part.id, Kind::Separator);
                fake.is_enabled = part.is_enabled;
                let number = self.control(&fake, ControlAction::Write, part.name.to_string(), true);
                let shown = if value.is_empty() { String::new() } else { format!(" = \"{}\"", value) };
                self.line(format!("[{number}] field \"{}\"{shown}{}", part.name, if part.is_enabled { "" } else { " (disabled)" }));
            }
            PartValue::IsOn(is_on) => {
                let mut fake = Widget::new(part.id, Kind::Separator);
                fake.is_enabled = part.is_enabled;
                let number = self.control(&fake, ControlAction::Fixed(Change::Clicked), part.name.to_string(), true);
                self.line(format!(
                    "[{number}] switch \"{}\" {} {}",
                    part.name,
                    if *is_on { "on" } else { "off" },
                    if part.is_enabled { "" } else { "(disabled)" }
                ));
            }
            PartValue::Picked { options, chosen } => {
                let mut fake = Widget::new(part.id, Kind::Separator);
                fake.is_enabled = part.is_enabled;
                let number = self.control(&fake, ControlAction::Pick, part.name.to_string(), true);
                let picked = chosen.map(|chosen| format!(", chosen {chosen}")).unwrap_or_default();
                self.line(format!(
                    "[{number}] choice \"{}\" ({}{picked}){}",
                    part.name,
                    self.options_text(options),
                    if part.is_enabled { "" } else { " (disabled)" }
                ));
            }
            PartValue::Canvas(look) => self.canvas(look),
            PartValue::Image(_) | PartValue::AsWritten => {}
        }
    }

    fn table(&mut self, widget: &Widget, look: &TableLook) {
        let heads: Vec<&str> = look.columns.iter().map(|column| column.title.as_str()).collect();
        if !heads.is_empty() {
            self.line(heads.join(" | "));
        }
        for row in &look.rows {
            let cells: Vec<&str> = row.iter().map(|cell| cell.text.as_str()).collect();
            self.line(cells.join(" | "));
        }
        if look.is_clickable && widget.is_enabled {
            let number = self.control(widget, ControlAction::Pick, "table".to_owned(), true);
            self.line(format!("[{number}] table rows: pick a row number"));
        }
    }

    fn widget(&mut self, widget: &Widget) {
        let tip = widget.tip.trim();
        match &widget.kind {
            Kind::Text { text, .. } | Kind::ItalicText { text, .. } => self.line(text),
            Kind::Title(text) => self.line(text),
            Kind::Link(label) => {
                let number = self.control(widget, ControlAction::Fixed(Change::Clicked), label.clone(), true);
                self.line(format!("[{number}] link \"{label}\"{}", self.disabled(widget)));
            }
            Kind::Button { label, question } => {
                let label = self.name_or_tip(label, widget, tip);
                let number = self.control(widget, ControlAction::Fixed(Change::Clicked), label.clone(), true);
                let confirms = if question.is_empty() { "" } else { " (asks the player to confirm)" };
                self.line(format!("[{number}] button \"{label}\"{}{confirms}", self.disabled(widget)));
            }
            Kind::DressedButton { label, question, .. } => {
                let label = self.name_or_tip(label, widget, tip);
                let number = self.control(widget, ControlAction::Fixed(Change::Clicked), label.clone(), true);
                let confirms = if question.is_empty() { "" } else { " (asks the player to confirm)" };
                self.line(format!("[{number}] button \"{label}\"{}{confirms}", self.disabled(widget)));
            }
            Kind::Toggle { label, is_on } => {
                let label = self.name_or_tip(label, widget, tip);
                let number = self.control(widget, ControlAction::Fixed(Change::Clicked), label.clone(), true);
                self.line(format!("[{number}] switch \"{label}\" {}{}", if *is_on { "on" } else { "off" }, self.disabled(widget)));
            }
            Kind::Input { label, value, placeholder, .. } => {
                let label = self.name_or_tip(label, widget, if placeholder.trim().is_empty() { tip } else { placeholder });
                let number = self.control(widget, ControlAction::Write, label.clone(), true);
                self.line(format!("[{number}] field \"{label}\" = \"{value}\"{}", self.disabled(widget)));
            }
            Kind::Slider { label, value, least, most, .. } => {
                let label = self.name_or_tip(label, widget, tip);
                let number = self.control(widget, ControlAction::Number, label.clone(), true);
                self.line(format!("[{number}] slider \"{label}\" = {value} ({least} to {most}){}", self.disabled(widget)));
            }
            Kind::Number { label, value, decimals, least, most, .. } => {
                let label = self.name_or_tip(label, widget, tip);
                let number = self.control(widget, ControlAction::Number, label.clone(), true);
                self.line(format!(
                    "[{number}] number \"{label}\" = {} ({least} to {most}){}",
                    number_text(*value, *decimals),
                    self.disabled(widget)
                ));
            }
            Kind::Choice { label, options, chosen } => {
                let label = self.name_or_tip(label, widget, tip);
                let number = self.control(widget, ControlAction::Pick, label.clone(), true);
                let picked = chosen.map(|chosen| format!(", chosen {chosen}")).unwrap_or_default();
                self.line(format!("[{number}] choice \"{label}\" ({}{picked}){}", self.options_text(options), self.disabled(widget)));
            }
            Kind::Radio { label, options, chosen } => {
                let label = self.name_or_tip(label, widget, tip);
                let number = self.control(widget, ControlAction::Pick, label.clone(), true);
                let picked = chosen.map(|chosen| format!(", chosen {chosen}")).unwrap_or_default();
                self.line(format!("[{number}] radio \"{label}\" ({}{picked}){}", self.options_text(options), self.disabled(widget)));
            }
            Kind::Segments { label, options, chosen } => {
                let label = self.name_or_tip(label, widget, tip);
                let number = self.control(widget, ControlAction::Pick, label.clone(), true);
                let picked = chosen.map(|chosen| format!(", chosen {chosen}")).unwrap_or_default();
                self.line(format!("[{number}] options \"{label}\" ({}{picked}){}", self.options_text(options), self.disabled(widget)));
            }
            Kind::Color { label, value } => {
                let label = self.name_or_tip(label, widget, tip);
                let number = self.control(widget, ControlAction::Color, label.clone(), true);
                self.line(format!("[{number}] colour \"{label}\" = #{:06x}{}", value.number(), self.disabled(widget)));
            }
            Kind::Progress { label, part } => self.line(format!("{label}: {:.0}%", part * 100.0)),
            Kind::Fold { title, is_open, inside } => {
                let number = self.control(widget, ControlAction::Fixed(Change::Clicked), title.clone(), true);
                self.line(format!("[{number}] fold \"{title}\" {}", if *is_open { "(open)" } else { "(closed)" }));
                if *is_open {
                    for child in inside {
                        self.widget(child);
                    }
                }
            }
            Kind::Item { look, controls } => {
                let label = if look.title.trim().is_empty() { look.detail.clone() } else { look.title.clone() };
                if widget.is_whole && !look.title.trim().is_empty() {
                    let number = self.control(widget, ControlAction::Fixed(Change::Clicked), look.title.clone(), true);
                    self.line(format!("[{number}] item \"{}\"{}", look.title, self.disabled(widget)));
                } else if !look.title.trim().is_empty() {
                    self.line(format!("- {}", look.title));
                }
                if !look.detail.trim().is_empty() {
                    self.line(format!("  {}", look.detail));
                }
                let _ = label;
                for control in controls {
                    self.widget(control);
                }
            }
            Kind::Table(look) => self.table(widget, look),
            Kind::Alert { text, button, .. } => {
                self.line(text);
                if !button.is_empty() {
                    let number = self.control(widget, ControlAction::Fixed(Change::Clicked), button.clone(), true);
                    self.line(format!("[{number}] button \"{button}\""));
                }
            }
            Kind::Rich(pieces) => {
                let mut line = String::new();
                for (index, piece) in pieces.iter().enumerate() {
                    line.push_str(&piece.text);
                    if piece.is_link {
                        let number = self.control(widget, ControlAction::Fixed(Change::Picked(index as u32)), piece.text.clone(), true);
                        line.push_str(&format!("[{number}]"));
                    }
                }
                self.line(line);
            }
            Kind::Tabs { heads, body, .. } => {
                for (index, head) in heads.iter().enumerate() {
                    let number = self.control(widget, ControlAction::Fixed(Change::Picked(index as u32)), head.title.clone(), true);
                    self.line(format!("[{number}] tab \"{}\"", head.title));
                }
                for child in body {
                    self.widget(child);
                }
            }
            Kind::View { parts, .. } => {
                for part in parts {
                    self.part(part);
                }
            }
            Kind::Canvas(look) => self.canvas(look),
            Kind::Code(text) => self.line(text),
            _ => {}
        }
        let handled_whole = matches!(
            widget.kind,
            Kind::Button { .. }
                | Kind::DressedButton { .. }
                | Kind::Link(_)
                | Kind::Toggle { .. }
                | Kind::Input { .. }
                | Kind::Slider { .. }
                | Kind::Number { .. }
                | Kind::Choice { .. }
                | Kind::Radio { .. }
                | Kind::Segments { .. }
                | Kind::Color { .. }
                | Kind::Fold { .. }
                | Kind::Item { .. }
                | Kind::Table(_)
                | Kind::Alert { .. }
                | Kind::Rich(_)
                | Kind::Tabs { .. }
                | Kind::View { .. }
        );
        if widget.is_whole
            && !handled_whole
            && matches!(widget.kind, Kind::Row(_) | Kind::Column(_) | Kind::Box { .. } | Kind::Group { .. })
        {
            let label = if !widget.tip.trim().is_empty() { widget.tip.trim().to_owned() } else { "row".to_owned() };
            let number = self.control(widget, ControlAction::Fixed(Change::Clicked), label.clone(), true);
            self.line(format!("[{number}] click {label}"));
        }
        for child in widget.kind.inside() {
            if matches!(widget.kind, Kind::Fold { .. } | Kind::Tabs { .. } | Kind::Item { .. } | Kind::View { .. }) {
                continue;
            }
            self.widget(child);
        }
    }
}

pub fn read(widgets: &[Widget], phrases: &Phrases) -> Read {
    let mut reader = Reader { phrases, lines: Vec::new(), controls: Vec::new() };
    for widget in widgets {
        reader.widget(widget);
    }
    while reader.lines.last().is_some_and(|line| line.trim().is_empty()) {
        reader.lines.pop();
    }
    Read { text: reader.lines.join("\n"), controls: reader.controls }
}
