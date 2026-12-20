# Fixed commands only. Labels and message are data, including brackets and dollar signs.
if {[catch {
    package require Tk 8.6
    wm withdraw .
    wm title . $::env(ASTRA_WINDOW_TITLE)
    wm minsize . 320 140
    wm protocol . WM_DELETE_WINDOW {destroy .}
    ttk::frame .panel -padding 20
    pack .panel -fill both -expand 1
    if {$::env(ASTRA_WINDOW_MESSAGE) ne ""} {
        ttk::label .message -text $::env(ASTRA_WINDOW_MESSAGE) -wraplength 420 -justify left
        pack .message -in .panel -fill x -pady {0 18}
    }
    ttk::button .go -text $::env(ASTRA_WINDOW_LABEL) -command {exit 10} -default active
    if {$::env(ASTRA_WINDOW_SECONDARY) ne ""} {
        ttk::button .other -text $::env(ASTRA_WINDOW_SECONDARY) -command {exit 11}
        pack .go -in .panel -side right -padx {12 0}
        pack .other -in .panel -side right
    } else {
        pack .go -in .panel -expand 1
    }
    bind . <Return> {.go invoke}
    bind . <Escape> {destroy .}
    wm deiconify .
    focus .go
    tkwait window .
} message]} {
    puts stderr "Tk: $message"
    exit 1
}
exit 0
