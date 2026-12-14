# The README demo. From the repository root:
#
#   cargo build --release && vhs docs/demo/demo.tape
#
# Writes docs/demo/demo.gif and docs/demo/demo.png. Needs vhs, ttyd and ffmpeg.
# The REPL runs with an empty config and history folder, so local settings do not show.

Output docs/demo/demo.gif

Set Shell "bash"
Set FontFamily "JetBrainsMono Nerd Font Mono"
Set FontSize 20
Set Width 1200
Set Height 720
Set Padding 24
Set Theme "Catppuccin Mocha"
Set TypingSpeed 60ms

Hide
Type "export XDG_CONFIG_HOME=$(mktemp -d) XDG_STATE_HOME=$(mktemp -d) PS1='$ '"
Enter
Type "clear && ./target/release/rustcalc3 --no-rc --theme catppuccin-mocha"
Enter
Sleep 1s
Show

Sleep 500ms
Type "1/3 + 1/6"
Enter
Sleep 800ms
Type "sqrt 8"
Enter
Sleep 800ms
Type "_ * sqrt 2"
Enter
Sleep 1s
Type "$r = 3 cm"
Enter
Sleep 800ms
Type "pi * $r^2"
Enter
Sleep 1s
Type "_ to mm^2"
Enter
Sleep 1s
Type "#hyp($a, $b) = sqrt($a^2 + $b^2)"
Enter
Sleep 800ms
Type "#hyp(5, 12)"
Enter
Sleep 1s
Type "$rr + 1"
Enter
Sleep 2s

Screenshot docs/demo/demo.png
Sleep 2s
