function day(value) {
    if (!/^\d{4}-\d{2}-\d{2}$/.test(value || "")) return NaN
    const time = Date.parse(value + "T00:00:00Z")
    return isFinite(time) && new Date(time).toISOString().slice(0,10) === value ? time : NaN
}
function date(time) { return new Date(time).toISOString().slice(0,10) }
function games(report) {
    let result = []
    ;(report.groups || []).forEach(function(g) {
        (g.analysed || []).forEach(function(a) { result.push(Object.assign({},a,{key:g.key,visits:g.visits})) })
    })
    result = result.concat((report.pending || []).map(function(g) { return Object.assign({},g,{key:null,decisions:0}) }))
    return result.sort(function(a,b) { return String(a.date || "").localeCompare(String(b.date || "")) || a.game_id-b.game_id })
}
function startForMonths(today, months) {
    const end = new Date(day(today)), target = new Date(Date.UTC(end.getUTCFullYear(),end.getUTCMonth()-months,1))
    const last = new Date(Date.UTC(target.getUTCFullYear(),target.getUTCMonth()+1,0)).getUTCDate()
    target.setUTCDate(Math.min(end.getUTCDate(),last))
    return date(target.getTime())
}
// settings_key is the nine-field provenance tuple from personal_report.rs.
// Only komi is omitted: each move's loss is still evaluated at its game's komi.
function comparableKey(key) {
    try {
        const parts = JSON.parse(key)
        if (Array.isArray(parts) && parts.length === 9) {
            parts[7] = null
            return JSON.stringify(parts)
        }
    } catch (e) {}
    return key // Unknown formats must never be silently combined.
}
function assessed(game) {
    const counts = game.buckets || [], n = game.decisions || 0
    return game.complete === true && n > 0 && counts.length === 4 && counts.every(function(v) { return Number.isFinite(v) && v >= 0 })
        && counts.reduce(function(a,b) { return a+b },0) === n
}
function contributingSettings(report, contributing) {
    const visits = new Set(), engines = new Set(), networks = new Set(), configs = new Set()
    contributing.forEach(function(g) {
        visits.add(g.visits)
        const raw = (report.run_settings || {})[g.run_id]
        if (!raw) return
        engines.add(JSON.stringify(raw[0]))
        networks.add(raw[1])
        configs.add(raw[2])
    })
    return {mixed: Math.max(visits.size, engines.size, networks.size, configs.size) > 1,
        visits: Array.from(visits).sort(function(a,b) { return a-b }),
        engines: engines.size, networks: networks.size, configs: configs.size}
}
function settings(report, from, to) {
    const result = [], byKey = {}, start = from ? day(from) : -Infinity, end = to ? day(to) : Infinity
    ;(report.groups || []).forEach(function(g) {
        const key = comparableKey(g.key)
        let option = byKey[key]
        if (!option) {
            option = {key:key,keys:[],visits:g.visits,rules:g.rules,board_size:g.board_size,games:0}
            byKey[key] = option; result.push(option)
        }
        option.keys.push(g.key)
        option.games += (g.analysed || []).filter(function(a) {
            const t = day(a.date)
            return isFinite(t) && t >= start && t <= end && assessed(a)
        }).length
    })
    return result.sort(function(a,b) { return b.visits-a.visits || String(a.rules).localeCompare(String(b.rules)) || String(a.key).localeCompare(String(b.key)) })
}
// The overview uses one selected run per game across depths and engine builds.
function allOption(report, from, to) {
    const options = settings(report, from, to)
    if (!options.length) return []
    return [{key:"*", keys:options.reduce(function(a,g) { return a.concat(g.keys) },[]),
        games:options.reduce(function(n,g) { return n+g.games },0), all:true}]
}
function prepare(report, key, bucket, from, to, grouping, blockSize, weeklyAnchor, today) {
    const keys = Array.isArray(key) ? key : [key]
    const lapses = bucket === "lapses"
    const eligible = function(g) { return assessed(g) && (!lapses || typeof g.lapse === "boolean") }
    const matches = function(g) { return keys.indexOf(g.key) >= 0 }
    const all = games(report), start = from ? day(from) : -Infinity, end = to ? day(to) : Infinity
    if (isNaN(start) || isNaN(end) || start > end) return {error:"Enter valid dates, with From no later than To.",points:[]}
    const anchor = day(weeklyAnchor), anchored = grouping === "week" && isFinite(anchor)
    const dated = all.filter(function(g) { const t=day(g.date); return isFinite(t) && t>=start && t<=end && (!anchored || t>=anchor) })
    const contributing = dated.filter(function(g) { return matches(g) && eligible(g) })
    // Calendar bins retain empty internal periods as gaps. Game-based views
    // contain contributing games only, with the exclusions counted separately.
    const input = grouping === "each" || grouping === "games" ? contributing : dated
    const bins = [], byKey = {}
    input.forEach(function(g,i) {
        const time = day(g.date), d = new Date(time)
        let name, binKey, t = time
        if (grouping === "week") { t = anchored ? anchor + Math.floor((time-anchor)/(7*86400000))*7*86400000 : time - ((d.getUTCDay()+6)%7)*86400000; name = date(t) + " – " + date(t+6*86400000) }
        else if (grouping === "month") { t = Date.UTC(d.getUTCFullYear(),d.getUTCMonth(),1); name = date(t).slice(0,7) }
        else if (grouping === "each") { name = g.title; binKey = "game:"+g.game_id }
        else { name = "Block " + (Math.floor(i/Math.max(1,blockSize))+1) }
        binKey = binKey || name
        let bin = byKey[binKey]
        if (!bin) { bin = {name:name,time:t,from:g.date,to:g.date,games:[],moves:0,count:0,complete:0,partial:0,pending:0,other:0}; byKey[binKey]=bin; bins.push(bin) }
        bin.to=g.date; bin.games.push(g)
        if (g.different) bin.other++
        else if (!g.key) bin.pending++
        else if (!matches(g)) bin.other++
        else {
            if (g.complete) bin.complete++; else bin.partial++
            if (eligible(g)) {
                bin.moves += g.decisions
                bin.eligible = (bin.eligible || 0) + 1
                bin.count += lapses ? Number(g.lapse) : g.buckets[bucket]
                bin.visits=bin.visits || []
                if (Number.isFinite(g.visits) && bin.visits.indexOf(g.visits)<0) bin.visits.push(g.visits)
            }
        }
    })
    if (grouping === "week" && bins.length) {
        const byTime = {}
        bins.forEach(function(b) { byTime[b.time] = b })
        const firstTime = bins[0].time, lastTime = bins[bins.length-1].time
        if ((lastTime-firstTime)/(7*86400000) <= 10000) {
            bins.length = 0
            for (let time=firstTime; time<=lastTime; time+=7*86400000) {
                const firstDate = date(time), lastDate = date(time+6*86400000)
                const bin = byTime[time] || {time:time,games:[],moves:0,count:0,complete:0,partial:0,pending:0,other:0}
                bin.name = firstDate+" – "+lastDate
                bin.from = firstDate; bin.to = lastDate
                bin.unfinished = isFinite(day(today)) && day(today)>=time && day(today)<=time+6*86400000
                bins.push(bin)
            }
        }
    }
    // Fit the displayed timeline to evidence for the selected analysis.
    const first = bins.findIndex(function(b) { return b.moves > 0 })
    let last = bins.length-1
    while (last >= 0 && !bins[last].moves) last--
    const points = grouping === "week" && anchored ? bins : first < 0 ? [] : bins.slice(first,last+1)
    points.forEach(function(b,i) {
        const denominator = lapses ? b.eligible : b.moves
        b.percent = denominator ? 100*b.count/denominator : null
        if (grouping === "games") b.time=day(b.to)
        b.order = i
        b.connect=i>0 && b.percent!==null && points[i-1].percent!==null
            && (grouping==="games" || grouping==="each" || (grouping==="week" ? b.time-points[i-1].time===7*86400000
                : new Date(b.time).getUTCFullYear()*12+new Date(b.time).getUTCMonth()
                  -new Date(points[i-1].time).getUTCFullYear()*12-new Date(points[i-1].time).getUTCMonth()===1))
    })
    return {settings:contributingSettings(report, contributing),error:"",points:points,undated:all.filter(function(g) {return !isFinite(day(g.date))}).length,
        games:dated.length,contributing:contributing.length,
        pending:dated.filter(function(g) {return !g.key && !g.different}).length,
        other:dated.filter(function(g) {return g.different || (g.key && !matches(g))}).length,
        unassessed:dated.filter(function(g) {return matches(g) && !eligible(g)}).length}
}

function summary(p, dateLimited) {
    if (p.error) return ""
    // Undated games cannot be assigned to a particular date range.
    const total = p.games + (dateLimited ? 0 : p.undated)
    let headline
    if (!total)
        headline = dateLimited ? qsTr("No games in this date range.") : qsTr("No games selected.")
    else if (p.contributing === total)
        headline = total === 1 ? qsTr("1 game included.") : qsTr("All %1 games included.").arg(total)
    else
        headline = total === 1 ? qsTr("0 of 1 game included.")
                               : qsTr("%1 of %2 games included.").arg(p.contributing).arg(total)

    const reasons = []
    if (p.pending) reasons.push(qsTr("%1 awaiting analysis").arg(p.pending))
    if (p.other) reasons.push(qsTr("%1 excluded by analysis settings").arg(p.other))
    if (p.unassessed) reasons.push(qsTr("%1 without complete analysis of your moves").arg(p.unassessed))
    if (p.undated && !dateLimited) reasons.push(qsTr("%1 without a recorded date").arg(p.undated))
    if (reasons.length) headline += "\n" + reasons.join(" · ")
    if (p.undated && dateLimited)
        headline += "\n" + (p.undated === 1 ? qsTr("1 undated game outside this count.")
                                          : qsTr("%1 undated games outside this count.").arg(p.undated))
    return headline
}
