// KataGo setup choices shared by the setup dialog and the analysis panels.

// The saved `engine` setting: "remote" selects a remote engine. Anything
// else, including no setting at all (every setup saved before remote engines
// existed), means KataGo on this computer.
function isRemote(engine) {
    return String(engine || "").trim() === "remote"
}

function hasOverride(environment, key) {
    return Object.prototype.hasOwnProperty.call(environment || {}, key)
}

// The setup dialog's fields from the saved settings. Your own installation
// and a remote engine are saved separately, so switching between them keeps
// both. The BERMUDA_KATAGO_* environment overrides apply to your own
// installation only.
function load(settings, environment) {
    const local = function(key) {
        return hasOverride(environment, key) ? environment[key] : String(settings[key] || "")
    }
    return {
        remote: isRemote(settings.engine),
        executable: local("executable"),
        model: local("model"),
        config: local("config"),
        remoteExecutable: String(settings.remote_executable || ""),
        remoteName: String(settings.remote_name || "")
    }
}

// Save a tested choice. Saving one kind never changes the other's settings,
// and values from environment overrides are never saved.
function save(settings, environment, remote, fields) {
    if (remote) {
        settings.engine = "remote"
        settings.remote_executable = String(fields.remoteExecutable).trim()
        settings.remote_name = String(fields.remoteName).trim()
        return
    }
    settings.engine = "local"
    for (const key of ["executable", "model", "config"])
        if (!hasOverride(environment, key)) settings[key] = fields[key]
}

// Whether your own installation is set up (saved, or chosen by an environment
// override), whichever engine is in use: Guided setup shows it either way.
function hasLocalSetup(model, environment) {
    return hasOverride(environment, "model") || String(model || "").length > 0
}

// The program to start for the saved engine choice.
function program(engine, executable, remoteExecutable) {
    return isRemote(engine) ? String(remoteExecutable || "") : String(executable || "")
}

// What a passed Test applies to: Save needs a test of exactly this selection.
// A remote engine has no local network or configuration, so its name stands
// in for them; the local paths are kept but play no part.
function selectionKey(remote, executable, model, config, remoteName) {
    return remote ? JSON.stringify(["remote", executable, String(remoteName).trim()])
                  : JSON.stringify([executable, model, config])
}

// The default name for a remote engine: its program's file name.
function defaultName(program) {
    return String(program || "").split(/[\\/]/).pop().replace(/\.(exe|bat|cmd|sh)$/i, "")
}

// What the engine reported for KataGo's version query (JSON from the setup
// controller): {version, network} with empty strings for anything missing.
function reported(json) {
    let answer = {}
    try { answer = JSON.parse(json || "{}") || {} } catch (error) { answer = {} }
    const identity = answer.identity || null
    return {
        version: answer.version ? String(answer.version) : "",
        network: identity && identity.network ? String(identity.network) : ""
    }
}
