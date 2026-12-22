use super::super::controls::{Delay, DelayMode, SliderSection, TextInput};
use super::blocks::{Block, HeaderOption, Section, TitleSource, section};
use super::caption::Caption;
use super::choices::{Checks, Radio};
use super::control::Control;
use super::{ControlId, Form};

impl Form {
    pub fn section(&mut self, title: Caption, child: Block) {
        self.blocks.push(section(title, child));
    }

    pub fn radio_section(&mut self, title: Caption, options: Vec<(i32, Caption)>) -> ControlId {
        self.grid_section(title, Radio::new(options))
    }

    pub fn grid_section(&mut self, title: Caption, radio: Radio) -> ControlId {
        let id = self.add(Control::Radio(radio));
        self.section(title, Block::Control(id));
        id
    }

    pub fn checks_section(&mut self, title: Caption, options: Vec<(i32, Caption)>) -> ControlId {
        let id = self.add(Control::Checks(Checks::new(options)));
        self.section(title, Block::Control(id));
        id
    }

    pub fn input_section(&mut self, title: Caption, max_chars: usize) -> ControlId {
        let id = self.add(Control::Input(TextInput::new(max_chars)));
        self.section(title, Block::Control(id));
        id
    }

    pub fn slider_section(&mut self, slider: SliderSection) -> ControlId {
        let (id, block) = self.slider_block(slider);
        self.blocks.push(block);
        id
    }

    pub fn slider_block(&mut self, slider: SliderSection) -> (ControlId, Block) {
        let number = slider.number.is_some();
        let key = slider.key.clone();
        let id = self.add(Control::Slider(slider));
        let (title, left, title_y_offset) = if number {
            (TitleSource::Fixed(Caption::Key(key)), Some(HeaderOption::Number(id)), self.metrics().named_input_offset)
        } else {
            (TitleSource::Slider(id), None, 0)
        };
        let block = Block::Section(Section {
            title,
            header: true,
            splitter: true,
            title_y_offset,
            left,
            right: Vec::new(),
            child: Box::new(Block::Control(id)),
            expand: None,
            key: None,
        });
        (id, block)
    }

    pub fn delay_section(&mut self) -> ControlId {
        let id = self.add(Control::Delay(Delay::default()));
        self.blocks.push(Block::Section(Section {
            title: TitleSource::Fixed(Caption::params("delay.seconds")),
            header: true,
            splitter: true,
            title_y_offset: self.metrics().named_input_offset,
            left: Some(HeaderOption::Number(id)),
            right: vec![HeaderOption::DelayMode(id)],
            child: Box::new(Block::Control(id)),
            expand: None,
            key: None,
        }));
        id
    }
}

pub fn delay_mode_options() -> [(DelayMode, &'static str); 2] {
    [(DelayMode::Standard, "wiredfurni.params.delay.mode.standard"), (DelayMode::Precise, "wiredfurni.params.delay.mode.precise")]
}
