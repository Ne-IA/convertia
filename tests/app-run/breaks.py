"""What the run has to see (spec §6.4.6). `run.py --breaks` plants each of these faults at the edge of the app, where the tests
of its two halves hardly look, and plays its flow with that one switched on: it has to turn red at the look named here.

fault: (flow, the look that turns red, text in the sources of the app, text in its place)

The text is looked for in src-tauri/src and src and has to stand there once; a run without --breaks only warns when it does not.
In the new text <OLD> is the old one, and <ON> is true while this fault is switched on."""

BREAKS = {
    "the window is never shown": (
        "everyday", 'sees("Drop files here, or click to choose files")',
        "window.show().ok();", "if !<ON> { <OLD> }"),
    "a drag is answered with a move": (
        "everyday", 'hears("copy")',
        "data.dropEffect =", "if (!<ON>) <OLD>"),
    "window events are never delivered": (
        "everyday", 'sees("2 CSV files")',
        "dispatch_window_event(window.app_handle(), event)", "if !<ON> { <OLD> }"),
    "a drop does nothing": (
        "everyday", 'sees("2 CSV files")',
        "launch_intake::forward_launch_intake(app, paths.clone(), crate::domain::IntakeOrigin::Drop);", "if !<ON> { <OLD> }"),
    "a drop loses its first file": (
        "everyday", 'sees("2 CSV files")',
        "if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event {",
        "<OLD> let paths = &paths[usize::from(<ON>)..].to_vec();"),
    "the window is never told of new files": (
        "everyday", 'sees("2 CSV files")',
        "nudge_intake(app);", "if !<ON> { <OLD> }"),
    "Convert has no effect": (
        "everyday", 'sees("Results")',
        "let app_for_run = app.clone();", "if <ON> { return Ok(run_id); } <OLD>"),
    "the window ignores that a run has started": (
        "everyday", 'sees("Results")',
        'event.type === "runStarted"', "<OLD> && !<ON>"),
    "the result is left out": (
        "everyday", r'cells("Umsätze 2026.tsv", "\t", sales)',
        "disposition: WriteDisposition::Published { output },",
        "disposition: { if <ON> { std::fs::remove_file(&output).ok(); } WriteDisposition::Published { output } },"),
    "the last cell of each line is lost": (
        "everyday", r'cells("Umsätze 2026.tsv", "\t", sales)',
        ".write_byte_record(&record)",
        ".write_byte_record(&record.iter().take(record.len() - usize::from(<ON>)).collect())"),
    "a source gets one byte more": (
        "everyday", 'holds(sales, customers, "Umsätze 2026.tsv", "Kunden.tsv")',
        "let bytes = std::fs::read(source).map_err(TransformError::Read)?;",
        "<OLD> if <ON> { std::fs::OpenOptions::new().append(true).open(source)"
        '.and_then(|mut file| std::io::Write::write_all(&mut file, b" ")).ok(); }'),
    "Open folder has no effect": (
        "everyday", "opened(folder)",
        "let opener = app.clone();", "if <ON> { return Ok(()); } <OLD>"),
}

# What a flow may not hold. run.py refuses each of these, or it does not begin.
REFUSED = (
    'if folder:\n    sees("Results")',
    'try:\n    sees("Results")\nexcept Exception:\n    pass',
    'for word in []:\n    sees("Results")',
    "raise SystemExit",
    "exit()",
    'sees("Results") if folder == "" else None',
    "sees = hears",
    'sees = table("a.csv", ";", [])',
    'press("Convert more")',
)
