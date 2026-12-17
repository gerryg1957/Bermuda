function count(value) {
    return Number.isFinite(value) ? String(value) : qsTr("unavailable")
}

function position(entry) {
    return qsTr("Root visits before move: %1 · Budget: %2")
        .arg(count(entry.root_visits)).arg(count(entry.visit_budget))
}

function candidates(entry) {
    return qsTr("Candidate visits in that search\nRecommendation: %1\nPlayed move: %2")
        .arg(count(entry.best_candidate_visits)).arg(count(entry.played_candidate_visits))
}
