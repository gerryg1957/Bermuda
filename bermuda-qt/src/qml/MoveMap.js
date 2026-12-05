function fraction(loss, maximum, compressed) {
    const value = Math.max(0, loss)
    return compressed ? Math.log(1 + value) / Math.log(1 + maximum) : value / maximum
}
function ticks(maximum, compressed) {
    if (!compressed) return [0,1,2,3,4].map(function(i) { return maximum*i/4 })
    const values = [0,1,2,3,5]
    for (let scale=10; scale<=maximum; scale*=10) {
        [1,2,5].forEach(function(n) { values.push(n*scale) })
    }
    return values.filter(function(n) { return n<=maximum })
}
function counts(entries, near, costly) {
    const result = {matched:0, compared:0, quadrants:[0,0,0,0]}
    entries.forEach(function(e) {
        if (e.distance===0) { result.matched++; return }
        result.compared++
        const index = (e.loss>=costly ? 0 : 2) + (e.distance<=near ? 0 : 1)
        result.quadrants[index]++
    })
    return result
}
