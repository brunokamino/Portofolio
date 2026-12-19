# Modal desktop adapter. User text is data, never interpolated into Tcl source.
if {[catch {
    package require Tk 8.6
    wm title . $::env(ASTRA_WINDOW_TITLE)
    wm minsize . 320 140
    ttk::button .go -text $::env(ASTRA_WINDOW_LABEL) -command {exit 10}
    pack .go -expand 1 -padx 32 -pady 24
    bind . <Return> {.go invoke}
    bind . <Escape> {destroy .}
    focus .go
    tkwait window .
} message]} {
    puts stderr "Tk: $message"
    exit 1
}
exit 0
