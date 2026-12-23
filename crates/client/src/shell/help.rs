/// What the program can be opened with.
pub const HELP: &str = "\
Without anything it opens the game. With the file of a plugin it also asks whether to add it.

  --hotel <hotel>          which hotel: com, es, com.br, de, fr, it, nl, fi or com.tr
  --ticket <ticket>        enter with a ticket
  --login                  open the login screen, also with --demo
  --folder <folder>        work in another folder
  --help, --version

To try things without entering a hotel:
  --demo                   a hotel of its own, in this computer
  --plugins <folder>       the plugins of a folder, for whoever writes them (`cargo plugin dev` does it)
  --follow-terminal        do what is written in the terminal
  --stats                  show the frames per second and what is drawn
  --var <key>=<value>      change a variable of the hotel
  --gamedata <address>, --client-assets <address>, --fingerprint <text>, --no-cache

To take a picture without opening a window:
  --snapshot <file.png>    where to leave it
  --size <width>,<height>  --seconds <number>  --room-level <number>
  --show-window <name>     open that window or panel of a plugin; with --crop-window only that window is in the picture
  --show-tab <title>       open that tab of the window; several times for one inside another
  --after <seconds>        take the picture so long after the last thing that is done
  --stop-at-trouble        fail when a plugin breaks or something it is asked for does not exist
  --say <text>  --type <text>  --key <key>  --walk <x>,<y>  --open <icon>  --link <link>  --select unit:<number>
  --click <x>,<y>  --double-click, --right-click, --press, --move, --release, --hover";
