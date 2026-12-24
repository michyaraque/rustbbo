# Writing the texts of the interface

For the texts we write: our own windows, notices, questions and plugins. The texts of the original client come from the
hotel and stay as they are.

## Before writing

Look at the window, not at the list of texts. Then answer:

- What does the player want to do here?
- What do they not know yet?
- What is already on the screen?

Write what helps with the first two and take away what repeats the third. A line under a title always says something new.

| Was | Is | Why |
|---|---|---|
| Installed / The ones you have | Installed / Turned on: 2 of 3 | the line repeated the title |
| Works on its own / It works while it is on | nothing | neither line helped |
| Discover / The list to choose from | Discover / Every plugin is reviewed before it is published | now it answers a doubt |

## Four checks, in this order

1. **It is useful.** The player can do or decide something with it.
2. **It is short.** Take words away until the meaning changes. What matters goes first.
3. **It sounds like a person.** Read it aloud: nobody says "an error has occurred".
4. **It is clear.** One meaning, with the exact verb and the same word as in the rest of the client.

## Each kind of text

| Text | How | Example |
|---|---|---|
| Title | a noun that says where you are, up to 40 letters | Permissions |
| Button | a verb and, when it is not obvious, what it acts on. Two to four words | Open folder |
| Switch | the name of what it turns on. Under it, only what the name does not say | Links |
| Field | its label is always seen. An example inside of it does not replace the label | Search |
| Loading | what is being loaded | Loading plugins… |
| Done | what has changed, in the past | Link copied |
| Tip | what will happen, or the name of an icon | Enlarge |

Capitals only at the beginning and in names. A title, a button or a switch has no full stop.

### Something failed

What failed, why if it is known, and what to do, in one or two sentences.

| Was | Is |
|---|---|
| Needs a newer client | Update the client to use it |
| It broke and has been stopped | It stopped because of an error |
| The list has not arrived | The list could not be loaded |

Do not blame the player ("invalid", "wrong") or show codes and names of messages: those go to the log. When there is
nothing they can do, say what still works: "The client is still running".

### Nothing to show

Say what is missing and offer the way to fill it, with a button when there is one: "You have no plugins yet", "See plugins".
When a search finds nothing, repeat what was searched and say what to try.

### A question

The title is the question with its verb: "Remove Robosort?". Under it, what will be lost and whether it can be undone. The
button that accepts repeats the verb, "Remove", so that it is understood without reading the rest. The one that leaves is
always "Cancel".

### A permission

What it lets the plugin do, seen from the player: "Read and write your private messages". When it can cost them something, say
it there: "Trade in your name. What is traded does not come back".

## The tone

Plain and close, and in Spanish always "tú". It changes with the moment:

- something routine: as short as it can be
- something new: one more sentence, with an example
- an error or something that is lost: serious, without jokes or exclamation marks

## One word for each thing

| English | Spanish | It is not |
|---|---|---|
| turn on, turn off | activar, desactivar | enable, switch, encender |
| install, remove | instalar, quitar | add, uninstall, desinstalar |
| delete | borrar | what comes back or can be installed again |
| update | actualizar | upgrade, new version |
| settings | ajustes | preferences, configuración |
| click | hacer clic | press, which is for keys |
| press | pulsar | click |
| chat box | tu chat | input, caja de texto |

A new word that will be used twice goes in this table.

## In nine languages

- Whole sentences with their holes, such as `"%name% updated to version %version%"`. Never pieces that are joined: the order
  changes from one language to another.
- Avoid what depends on a number: "Turned on: 1 of 3" works for any, and "1 plugins" does not.
- Leave room. German, Dutch and Finnish are the longest, and there the short text of the others is cut.
- Translate the idea. If a sentence sounds translated, write it again from the beginning.

## Everybody has to understand it

- A colour or an icon alone says nothing: the word goes with it.
- A link says where it leads, never "here".
- Sentences of up to about 15 words when something has to be done.
- No metaphors, no sayings and no technical words outside of the developer mode.

## Before finishing

1. Look at it on the screen, in every language, with `--demo --hotel <es, com, de, fr, it, com.br, nl, fi, com.tr> --snapshot`.
   Nothing is cut and nothing is said twice.
2. Read only the titles and the buttons, from top to bottom. The window has to be understood with them alone.
3. Take the filler out: a sentence that would fit in any other program, two that say the same with other words, a list of
   three where one is enough, and an ending that sums up what was just said.
