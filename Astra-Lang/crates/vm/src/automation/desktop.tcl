# All records are data. Never evaluate a field or reply as a script.
proc unpack {data} {
    return [encoding convertfrom utf-8 [binary decode base64 [string range $data 1 end]]]
}
proc encodeField {s} {
    return :[binary encode base64 -maxlen 0 [encoding convertto utf-8 $s]]
}
proc dialog {header} {
    global answer values
    unset -nocomplain values
    lassign $header title ok cancel
    wm title . [unpack $title]
    wm protocol . WM_DELETE_WINDOW {set ::answer cancel}
    bind . <Escape> {set ::answer cancel}
    bind . <Control-Return> {set ::answer ok; break}
    ttk::frame .body -padding 18
    pack .body -expand 1 -fill both
    ttk::frame .body.actions
    pack .body.actions -side bottom -fill x -pady 8
    ttk::button .body.actions.ok -text [unpack $ok] -command {set ::answer ok} -default active
    ttk::button .body.actions.cancel -text [unpack $cancel] -command {set ::answer cancel}
    pack .body.actions.ok .body.actions.cancel -side right -padx 4
    canvas .body.c -highlightthickness 0 -width 460 -height 1 -background [ttk::style lookup TFrame -background]
    ttk::scrollbar .body.scroll -command {.body.c yview}
    .body.c configure -yscrollcommand {.body.scroll set}
    pack .body.c -side left -expand 1 -fill both
    ttk::frame .body.c.f
    .body.c create window 0 0 -anchor nw -window .body.c.f -tags form
    bind .body.c <Configure> {.body.c itemconfigure form -width %w}
    bind .body.c.f <Configure> {.body.c configure -scrollregion [.body.c bbox all]}
    set inputs {}
    set index 0
    while {[gets stdin record] >= 0 && $record ne "."} {
        lassign $record kind label initial
        set caption [unpack $label]
        set w .body.c.f.w[incr index]
        if {$kind ne "check"} {
            ttk::label $w-label -text $caption -wraplength 430
            pack $w-label -fill x -pady {6 3}
        }
        if {$kind eq "label"} {continue}
        set values($index) [unpack $initial]
        switch -- $kind {
            input - password {
                ttk::entry $w -textvariable ::values($index)
                if {$kind eq "password"} {$w configure -show *}
                bind $w <Return> {set ::answer ok; break}
            }
            text {
                text $w -height 6 -width 32 -wrap word -undo 1
                $w insert 1.0 $values($index)
            }
            select {
                set choices [lmap item [lrange $record 3 end] {unpack $item}]
                ttk::combobox $w -state readonly -values $choices -textvariable ::values($index)
            }
            check {ttk::checkbutton $w -text $caption -variable ::values($index)}
            default {error "invalid field"}
        }
        pack $w -fill x -pady {0 6}
        lappend inputs [list $kind $w $index]
    }
    if {[eof stdin]} {exit}
    update idletasks
    set height [winfo reqheight .body.c.f]
    set limit [expr {max(120, int(0.65 * [winfo screenheight .]))}]
    if {$height > $limit} {pack .body.scroll -side right -fill y}
    .body.c configure -height [expr {min($height,$limit)}]
    wm geometry . {}
    wm deiconify .
    if {[llength $inputs]} {focus [lindex $inputs 0 1]} else {focus .body.actions.ok}
    vwait ::answer
    set reply [list $answer]
    if {$answer eq "ok"} {
        foreach control $inputs {
            lassign $control kind w id
            if {$kind eq "text"} {set values($id) [$w get 1.0 end-1c]}
            lappend reply [encodeField $values($id)]
        }
    }
    wm withdraw .
    destroy .body
    unset -nocomplain values
    puts [join $reply " "]
    flush stdout
}
if {[catch {
    package require Tk 8.6
    wm withdraw .
    while {[gets stdin header] >= 0} {dialog $header}
} reason]} {puts stderr "AstraUI: $reason"; exit 1} else {exit 0}
