# Gives a pad's profile the hotkeys the other emulators have: held with Select, X opens the menu, R1
# saves the state, L1 loads it and R2 is fast forward. They have to be in the profile, since
# RetroArch counts buttons and every pad counts its own way. X takes the menu over from the guide
# button, which belongs to Steam. A pad without a Select button of its own is left as it is.
function value(line) {
  sub(/^[^=]*=[ \t]*/, "", line)
  sub(/[ \t\r]*$/, "", line)
  return line
}
function hotkey(name, from) {
  if (from "_btn" in is) print name "_btn = " is[from "_btn"]
  else if (from "_axis" in is) print name "_axis = " is[from "_axis"]
}
{ line[NR] = $0 }
/^input_[a-z0-9_]+_(btn|axis)[ \t]*=/ { split($0, part, /[ \t]*=/); is[part[1]] = value($0) }
END {
  ours = "input_select_btn" in is && !("input_enable_hotkey_btn" in is)
  menu = ours && "input_x_btn" in is
  for (n = 1; n <= NR; n++) if (!menu || line[n] !~ /^input_menu_toggle/) print line[n]
  if (ours) {
    print ""
    print "input_enable_hotkey_btn = " is["input_select_btn"]
    if (menu) hotkey("input_menu_toggle", "input_x")
    hotkey("input_save_state", "input_r")
    hotkey("input_load_state", "input_l")
    hotkey("input_hold_fast_forward", "input_r2")
  }
}
