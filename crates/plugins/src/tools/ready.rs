use super::area::Area;
use super::{Outcome, TellsResult, TellsValue, Tool, ToolField, ToolGroup, ToolInput, boxes, build, floor, listing, people, plugins, wired};

macro_rules! group {
    ($(#[doc = $about:literal])+ $group:ident $(stops with $stop:path)? {
        $($(#[doc = $help:literal])+ $tool:ident = $run:path, ($($argument:ident: $kind:ty = $meaning:literal),*);)+
    }) => {
        $(#[doc = $about])+
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct $group;

        impl ToolGroup for $group {
            const TOOLS: &'static [Tool<()>] = &[$(Tool {
                name: stringify!($tool),
                help: concat!($($help),+).trim_ascii_start(),
                fields: &[$(ToolField {
                    name: stringify!($argument),
                    help: $meaning,
                    schema: <$kind>::schema,
                    is_optional: <$kind as ToolInput>::IS_OPTIONAL,
                }),*],
                run: |(), given| {
                    let _ = given;
                    Ok(Outcome($run($(given.take::<$kind>(stringify!($argument))?),*)).told())
                },
            }),+];
            $(const STOP: Option<fn()> = Some($stop);)?
        }
    };
}

group! {
    /// The room: its floor and its furni, in very few words. Nothing says who is in it, who owns a furni or what is written in one.
    RoomTools {
        /// The floor and the furni of the room. Floor: a letter for each tile, its height, or x without floor; x grows to the right and y
        /// down the rows. Furni: a line for each kind, `code name size: f12@x,y` and behind where it looks, ^height and #state if not 0,
        /// and =colour if it can be painted. `f1..f8@2,2..5,3N` are alike and fill that area, one on each tile and row by row.
        look = listing::look, (words: Option<String> = "only the furni called so, as the player says it", area: Option<Area> = "x,y..x,y, only for a part of the room");
        /// How many furni there are, in total and of each kind. Never count a list yourself.
        count_furni = listing::count, (words: Option<String> = "the name, as the player says it", area: Option<Area> = "x,y..x,y, only for a part of the room");
    }
}

group! {
    /// The kinds of furni of the hotel.
    CatalogueTools {
        /// Kinds of furni that exist in the hotel, which the player may not have.
        find_furni = listing::find, (words: String = "the name, as the player says it");
    }
}

group! {
    /// The furni the player has, and those the Builders Club lends. It needs the permission `inventory`.
    InventoryTools stops with listing::stop {
        /// New furni the player can place with their code: of the inventory and, with words, of the Builders Club.
        list_placeable = listing::placeable, (words: Option<String> = "the name, as the player says it");
    }
}

group! {
    /// Changes the furni of the room: places, moves, turns, raises to any height, changes the state or the colour, picks up and goes back.
    /// It needs the permissions `furni`, `inventory` and `use_inventory`, and a talk with `Ai.automate`.
    FurniTools stops with build::stop {
        /// Builds, with one order in each line. Examples:
        /// `f12 6,4` moves the furni f12 to the tile 6,4;
        /// `f12 S` turns it to look south (N NE E SE S SW W NW);
        /// `f12 ^1.5` raises it to that exact height, also in the air;
        /// `f12,f15..f18 #1` gives all of them the state 1;
        /// `f12 =red` paints it, if it is a block that can be recoloured;
        /// `all CODE #1` changes all of a kind, or only those of an area: `all CODE 2,2..5,4 =red`;
        /// `all *=blue 2,2..5,4 =red` repaints the blue ones of any kind: without an area also those of other builds, so say it;
        /// `f12 6,4 S ^2 #1` does all of it;
        /// `+CODE 6,4 S` places a new one of what the player has, and so does `+"Name" 6,4 S`;
        /// `+CODE 2,2..5,4` fills an area with new ones;
        /// `-f12,f15` or `-all CODE` picks up;
        /// `undo` takes the last build back.
        /// Without ^ it rests on what is under it. Give all the orders at once: it answers the new ids and what was not done, so do not
        /// look again after it.
        build = build::run, (orders: String = "");
    }
}

group! {
    /// The plan of the room: its floor and its door. It draws in the editor of the floor of the client, where the player sees it and saves
    /// it, or not. Nothing changes in the room until then.
    FloorTools stops with floor::stop {
        /// Draws the plan of the room, with one order in each line: `2,2..6,6 1` gives that area the height 1 (0 to 32), `2,2..6,6 x` takes
        /// its floor away, `2,2..6,6 +1` raises it, `door 3,0 S` moves the door, `reset` begins again from the plan of the room. Each step
        /// people walk up is of 1. Tiles with furni do not change. The player has to save it in the editor: tell them.
        draw_floor = floor::run, (orders: String = "");
    }
}

group! {
    /// The wired of the room: how each box is set up, and the variables. It needs the permissions `users` and `wired`, and a talk with
    /// `Ai.automate` to change something.
    WiredTools stops with wired::stop_all {
        /// How boxes of the wired are set up, with the fields of their window: the chosen furni and then `[number] title: value`.
        look_boxes = boxes::look, (boxes: String = "such as f12,f13");
        /// Sets boxes of the wired up and saves them, one in each line: `f12 furni=f30,f31 [5]=2 [6]="a text" [7]=1,3`. An option is chosen by
        /// its number, several marks with commas, and what is not said stays. Look at a box before, to know its fields. A wired works when
        /// its trigger, its conditions, its selectors and its effects are stacked on the same tile. What works with what a selector chose needs
        /// the option of the selector in its source of users or furni.
        set_boxes = boxes::set, (changes: String = "");
        /// The variables of the wired of the room, such as scores, points and rounds, and what they are worth for the room, a furni or a
        /// user.
        look_wired = wired::look, (of: Option<String> = "room, the id of a furni or the name of a user");
        /// Changes what variables of the wired are worth, one in each line: `NAME = 5` of the room, `NAME of f12 = 5` of a furni,
        /// `NAME of Pip = 5` of a user. The ones that begin with @ are of the hotel, and changing them changes the furni or the user: where
        /// they are, where they look, what they hold. Look at their names first.
        set_wired = wired::set, (changes: String = "");
    }
}

group! {
    /// Who is in the room, and the avatar of the player. It needs the permissions `users`, `walk` and `look`, and a talk with
    /// `Ai.automate` to do things. The others are moved, turned or given something with the variables of `WiredTools`, where the
    /// player may change the wired.
    UserTools stops with people::stop {
        /// Who is in the room: where each one is, where they look and how high, and the numbers of what they hold and of their effect.
        look_users = people::look, ();
        /// The numbers of the effects and of the hand items with these words.
        find_looks = people::find, (words: String = "the name, as the player says it");
        /// The player does this, one order in each line: `walk 4,5`, `look E` or `look 4,5`, `dance Normal`, `effect 4`, `express Wave`,
        /// `rest Sit`, `drop` leaves what they hold, `stop` ends the dance and the effect. Only the player: not the others.
        act_as_player = people::act, (orders: String = "");
    }
}

group! {
    /// The other plugins installed in this client: find what they can do, run their commands and menus, and read or touch their windows and panels. It needs the permission `plugins`.
    PluginTools {
        /// Finds what installed plugins can do, from their commands, menus, windows and panels, and the plugins of the shop that are not installed.
        search = plugins::search, (words: String = "what you look for, such as a price or a furni");
        /// Runs a command or a menu entry of another installed plugin with its parameters, and gives what it shows or notifies.
        run = plugins::run, (plugin: String = "id of the plugin", action: String = "name of its action, command or menu entry", words: Option<String> = "its parameters, such as a furni or a user");
        /// Gives a window or a panel of another installed plugin as text, with a number for each control.
        read = plugins::read, (plugin: String = "id of the plugin", action: String = "name of its window, panel or action", given: Option<String> = "its parameters, such as a furni or a user");
        /// Presses, writes or chooses in a control of a window or a panel of another installed plugin, and gives it again as text.
        touch = plugins::touch, (plugin: String = "id of the plugin", action: String = "name of its window, panel or action", given: Option<String> = "its parameters, such as a furni or a user", control: u32 = "number of the control from read", change: String = "click, write <text>, pick <number>, slide <number> or color <name>");
    }
}
