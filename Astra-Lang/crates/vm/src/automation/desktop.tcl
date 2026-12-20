# All records are data. Never evaluate a field or reply as a script.
proc unpack {data} {
    return [encoding convertfrom utf-8 [binary decode base64 [string range $data 1 end]]]
}
proc encodeField {s} {
    return :[binary encode base64 -maxlen 0 [encoding convertto utf-8 $s]]
}
# Hints are separate widgets, never inserted into user data.
proc refreshHint {w} {
    if {![winfo exists $w.hint]} {return}
    if {[winfo class $w] eq "Text"} {
        set value [$w get 1.0 end-1c]
    } else {set value [$w get]}
    if {$value eq "" && [focus] ne $w} {
        place $w.hint -x 4 -y 3 -relwidth 0.94 -anchor nw
    } else {place forget $w.hint}
}
proc hint {w message color} {
    if {$message eq ""} {return}
    label $w.hint -text $message -anchor w -fg $color -bg white -borderwidth 0 -padx 0 -pady 0
    bind $w.hint <Button-1> [list focus $w]
    foreach event {<FocusIn> <FocusOut> <KeyRelease>} {
        bind $w $event +[list refreshHint $w]
    }
    refreshHint $w
}
proc pageRows {w target} {
    global pager
    set n [llength $pager($w,ids)]
    set size $pager($w,size)
    set last [expr {max(0, ($n+$size-1)/$size - 1)}]
    set page [expr {max(0,min($target,$last))}]
    set pager($w,page) $page
    set start [expr {$page*$size}]
    set end [expr {min($n,$start+$size)}]
    set children [$w.grid children {}]
    if {[llength $children]} {$w.grid delete $children}
    foreach id [lrange $pager($w,ids) $start [expr {$end-1}]] {
        $w.grid insert {} end -id $id -values [lindex $pager($w,rows) $id]
    }
    $w.grid yview moveto 0
    if {$n} {
        $w.nav.info configure -text "[expr {$start+1}]–$end / $n   ·   [expr {$page+1}]/[expr {$last+1}]"
    } else {$w.nav.info configure -text "Nenhum resultado"}
    foreach name {first prev} {$w.nav.$name configure -state [expr {$page ? "normal" : "disabled"}]}
    foreach name {next last} {$w.nav.$name configure -state [expr {$page < $last ? "normal" : "disabled"}]}
}
proc movePage {w delta} {
    global pager
    pageRows $w [expr {$pager($w,page)+$delta}]
}
proc filterRows {w} {
    global pager
    set needle [string tolower [set ::filters($w)]]
    set ids {}
    set id 0
    foreach row $pager($w,search) {
        if {$needle eq "" || [string first $needle $row] >= 0} {lappend ids $id}
        incr id
    }
    set pager($w,ids) $ids
    pageRows $w 0
}
proc buildTable {w record size} {
    global pager
    if {!$size} {set size [expr {max(4,min(20,([winfo screenheight .]-420)/32))}]}
    set pager($w,size) $size
    ttk::frame $w
    set count [lindex $record 3]
    set ids {}
    for {set i 0} {$i < $count} {incr i} {lappend ids c$i}
    ttk::entry $w.search
    ttk::treeview $w.grid -show headings -columns $ids -height [expr {min(10,$size)}] -selectmode browse
    ttk::scrollbar $w.sy -orient vertical -command [list $w.grid yview]
    ttk::scrollbar $w.sx -orient horizontal -command [list $w.grid xview]
    $w.grid configure -yscrollcommand [list $w.sy set] -xscrollcommand [list $w.sx set]
    grid $w.search -row 0 -column 0 -columnspan 2 -sticky ew -pady 4
    grid $w.grid -row 1 -column 0 -sticky nsew
    grid $w.sy -row 1 -column 1 -sticky ns
    grid $w.sx -row 2 -column 0 -sticky ew
    grid columnconfigure $w 0 -weight 1
    foreach id $ids header [lrange $record 4 [expr {3+$count}]] {
        $w.grid heading $id -text [unpack $header]
        $w.grid column $id -width 130 -minwidth 95
    }
    ttk::frame $w.nav
    grid $w.nav -row 3 -column 0 -columnspan 2 -sticky ew -pady 4
    foreach {name label delta} {first |< -2001 prev < -1 next > 1 last >| 2001} {
        ttk::button $w.nav.$name -width 3 -text $label -command [list movePage $w $delta]
    }
    ttk::label $w.nav.info -anchor center
    pack $w.nav.first $w.nav.prev -side left
    pack $w.nav.last $w.nav.next -side right
    pack $w.nav.info -fill x -expand 1
    set pager($w,rows) {}
    set pager($w,search) {}
    set row {}
    foreach x [lrange $record [expr {4+$count}] end] {
        lappend row [unpack $x]
        if {[llength $row] == $count} {
            lappend pager($w,rows) $row
            lappend pager($w,search) [string tolower [join $row " "]]
            set row {}
        }
    }
    set ::filters($w) ""
    filterRows $w
    $w.search configure -textvariable ::filters($w)
    trace add variable ::filters($w) write [list onFilter $w]
    bind $w.grid <Double-Button-1> {if {[llength [%W selection]]} {set ::answer ok}}
}
proc onFilter {w args} {
    if {[winfo exists $w.grid]} {filterRows $w}
}
proc dialog {header} {
    global answer values
    unset -nocomplain values
    lassign $header title ok cancel width padding
    wm title . [unpack $title]
    wm protocol . WM_DELETE_WINDOW {set ::answer cancel}
    bind . <Escape> {set ::answer cancel}
    bind . <Control-Return> {set ::answer ok; break}
    ttk::frame .body -padding $padding
    pack .body -expand 1 -fill both
    ttk::frame .body.actions
    pack .body.actions -side bottom -fill x -pady 8
    ttk::button .body.actions.ok -text [unpack $ok] -command {set ::answer ok} -default active
    ttk::button .body.actions.cancel -text [unpack $cancel] -command {set ::answer cancel}
    pack .body.actions.ok .body.actions.cancel -side right -padx 4
    canvas .body.c -highlightthickness 0 -width [expr {min($width,[winfo screenwidth .]-2*$padding-60)}] -height 1 -background [ttk::style lookup TFrame -background]
    ttk::scrollbar .body.scroll -command {.body.c yview}
    .body.c configure -yscrollcommand {.body.scroll set}
    pack .body.c -side left -expand 1 -fill both
    ttk::frame .body.c.f
    .body.c create window 0 0 -anchor nw -window .body.c.f -tags form
    bind .body.c <Configure> {.body.c itemconfigure form -width %w}
    bind .body.c.f <Configure> {.body.c configure -scrollregion [.body.c bbox all]}
    set host .body.c.f
    set tabs 0
    set inputs {}
    set index 0
    while {[gets stdin record] >= 0 && $record ne "."} {
        lassign $record kind label initial
        set caption [unpack $label]
        if {$kind eq "tab"} {
            if {!$tabs} {
                ttk::notebook .body.c.f.tabs
                pack .body.c.f.tabs -fill both -expand 1
            }
            set host .body.c.f.tabs.p[incr tabs]
            ttk::frame $host -padding 8
            .body.c.f.tabs add $host -text $caption
            continue
        }
        lassign [lrange $record 3 5] encoded color size
        set placeholder [unpack $encoded]
        set record [lreplace $record 3 5]
        set w $host.w[incr index]
        if {$kind ne "check"} {
            ttk::label $w-label -text $caption -wraplength [expr {$width-40}]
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
            table {
                buildTable $w $record $size
                hint $w.search $placeholder $color
            }
            check {ttk::checkbutton $w -text $caption -variable ::values($index)}
            default {error "invalid field"}
        }
        if {$kind in {input password text}} {hint $w $placeholder $color}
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
    if {[llength $inputs]} {
        set first [lindex $inputs 0 1]
        if {[winfo exists $first.search]} {set first $first.search}
        focus $first
    } else {focus .body.actions.ok}
    vwait ::answer
    set reply [list $answer]
    if {$answer eq "ok"} {
        foreach control $inputs {
            lassign $control kind w id
            if {$kind eq "table"} {set values($id) [$w.grid selection]}
            if {$kind eq "text"} {set values($id) [$w get 1.0 end-1c]}
            lappend reply [encodeField $values($id)]
        }
    }
    wm withdraw .
    destroy .body
    unset -nocomplain ::pager ::filters
    unset -nocomplain values
    puts [join $reply " "]
    flush stdout
}
if {[catch {
    package require Tk 8.6
    wm withdraw .
    while {[gets stdin header] >= 0} {dialog $header}
} reason]} {puts stderr "AstraUI: $reason"; exit 1} else {exit 0}
