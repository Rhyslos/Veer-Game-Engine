# The command line

Veer can do a few things from a command prompt, with no window: useful before updating Veer on a project that matters, or to let a script check a game.

## Checking a project

```text
veer-game-engine --check-project "C:\Games\Meadow"
```

This opens the project as the editor would and looks for every problem the editor's **Problems** tab would show, then says whether the project checks out:

- every level, entity file, clips file and screen that can't be read, or has mistakes;
- mistakes in the game's code (each with its file and line), and links to methods that aren't there;
- tags that aren't in Project settings.

The report is printed, and kept in the project as `.reports/check-project.txt` (hidden from the Library). On Windows the finished program has no console to print to, so open that file. The check ends with 1 if there's an error, 0 if not (warnings don't fail it), and 2 if the project can't be opened, so a script can tell.

Pictures are checked as being there, not drawn: a damaged picture file is only found when the editor shows it.

Opening a project this way does what opening it in the editor does, such as giving new files their IDs; it never changes levels, code or settings.

`veer-game-engine --help` lists everything the command line can do.
