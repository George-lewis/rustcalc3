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
Set Height 1080
Set Padding 24
Set Theme "Catppuccin Mocha"
Set TypingSpeed 60ms

Hide
Type "export XDG_CONFIG_HOME=$(mktemp -d) XDG_STATE_HOME=$(mktemp -d) PS1='$ '"
Enter
# Write the commented templates now, so the first start in view has nothing to report.
Type "./target/release/rustcalc3 --init > /dev/null"
Enter
Type "clear && ./target/release/rustcalc3 --no-rc --theme catppuccin-mocha"
Enter
Sleep 1s
Show

Sleep 500ms
Type "sqrt 8"
Enter
Sleep 1s
Type "_ * sqrt 2"
Enter
Sleep 1200ms
Type "$r = 3 cm"
Enter
Sleep 800ms
Type "pi * $r^2"
Enter
Sleep 1500ms
Type "_ to mm^2"
Enter
Sleep 1200ms
Type "100 km/h to m/s"
Enter
Sleep 1s
Type "20 degC to degF"
Enter
Sleep 1200ms
Type "#hyp($a, $b) = sqrt($a^2 + $b^2)"
Enter
Sleep 800ms
Type "#hyp(1 m, 30 cm)"
Enter
Sleep 1500ms
Type "0xff + 0b1010"
Enter
Sleep 1s
Type "2^100 with exponent power"
Enter
Sleep 1500ms
Type "e^(i pi) + 1"
Enter
Sleep 1500ms
Type "sqrt(3 + 4i)"
Enter
Sleep 1200ms
Type "@1 * 3"
Enter
Sleep 1500ms
Type "$rr + 1"
Enter
Sleep 2s

Screenshot docs/demo/demo.png
Sleep 2s
