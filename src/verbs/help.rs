//! What `help` shows.

use crate::console::Console;

const LINES: &[&str] = &[
    "files & directories (Linux-style, miloOS names):",
    "  peek [path]         list files and folders (ls)",
    "  hop <path>          change directory (cd)",
    "  here                print current directory (pwd)",
    "  mkfold <path>       create directory (mkdir)",
    "  mkfile <path>       create empty file (touch)",
    "  read <path>         print file contents (cat)",
    "  write <path> <text> write text to file (>)",
    "  add <path> <text>   append text to file (>>)",
    "  dupe <src> <dst>    copy file (cp)",
    "  shift <src> <dst>   move/rename file or folder (mv)",
    "  toss <path>         delete file or empty folder (rm)",
    "  match <text> <path> search text in file (grep)",
    "  tally <path>        count lines, words, bytes (wc)",
    "  top <path> [n]      first n words/lines (head)",
    "  end <path> [n]      last n words/lines (tail)",
    "  compare <a> <b>     compare two files (diff)",
    "  wipe                clear screen (clear)",
    "  info                system info (uname -a)",
    "verbs (text & math):",
    "  say | upper | lower | reverse | sort | unique | number",
    "  calc | base | seq | sum | set | unset | vars | run",
    "verbs (unoKernel runtime):",
    "  edit <name> | sysinfo | uptime | time | sleep <ms>",
    "  save | load | spawn <prog> | bg <prog> | jobs | wait <id> | kill <id>",
    "  space | beep [hz] | volume [0-100] | network | lookup <name> | ping <address> | mouse",
];

pub(super) fn show(out: &mut dyn Console) {
    for line in LINES {
        out.write_line(line);
    }
}
