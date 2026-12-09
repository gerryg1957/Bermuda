const fs=require('fs'),vm=require('vm'),assert=require('node:assert/strict');
const c={};vm.createContext(c);
vm.runInContext(fs.readFileSync('bermuda-qt/src/qml/KataGoEngine.js','utf8'),c);
// Settings saved before remote engines existed have no engine setting: local.
for (const engine of [undefined,null,'','local','cloud']) assert.equal(c.isRemote(engine),false);
assert.equal(c.isRemote('remote'),true);assert.equal(c.isRemote(' remote '),true);
// A remote test covers its program and name; the kept local paths play no part.
const remote=c.selectionKey(true,'/bin/fwd','/n.bin.gz','/a.cfg','cloud');
assert.equal(remote,c.selectionKey(true,'/bin/fwd','/other.bin.gz','','cloud '));
assert.notEqual(remote,c.selectionKey(true,'/bin/fwd','/n.bin.gz','/a.cfg','desktop'));
assert.notEqual(remote,c.selectionKey(false,'/bin/fwd','/n.bin.gz','/a.cfg','cloud'));
assert.equal(c.selectionKey(false,'k','n','c','x'),JSON.stringify(['k','n','c']));
assert.equal(c.defaultName('/home/me/bin/katago-remote'),'katago-remote');
assert.equal(c.defaultName('C:\\Tools\\gpu-box.bat'),'gpu-box');
assert.deepEqual({...c.reported('{"version":"1.18.1","identity":{"network":"kata1-b18"}}')},{version:'1.18.1',network:'kata1-b18'});
assert.deepEqual({...c.reported('{"version":"1.18.1","identity":null}')},{version:'1.18.1',network:''});
assert.deepEqual({...c.reported('')},{version:'',network:''});
assert.deepEqual({...c.reported('not json')},{version:'',network:''});
// Local -> remote -> local keeps your own installation's settings untouched.
const settings={executable:'/opt/katago/katago',model:'/n.bin.gz',config:'/a.cfg'};
let fields=c.load(settings,{});
assert.equal(fields.remote,false);assert.equal(fields.remoteExecutable,'');assert.equal(fields.remoteName,'');
c.save(settings,{},true,{...fields,remoteExecutable:' /home/me/bin/katago-remote ',remoteName:' cloud '});
assert.deepEqual({...settings},{executable:'/opt/katago/katago',model:'/n.bin.gz',config:'/a.cfg',
  engine:'remote',remote_executable:'/home/me/bin/katago-remote',remote_name:'cloud'});
fields=c.load(settings,{});
assert.equal(fields.remote,true);assert.equal(fields.remoteExecutable,'/home/me/bin/katago-remote');
assert.equal(fields.executable,'/opt/katago/katago');assert.equal(fields.model,'/n.bin.gz');assert.equal(fields.config,'/a.cfg');
c.save(settings,{},false,fields);
assert.deepEqual({...settings},{executable:'/opt/katago/katago',model:'/n.bin.gz',config:'/a.cfg',
  engine:'local',remote_executable:'/home/me/bin/katago-remote',remote_name:'cloud'});
// The remote program never comes from the local executable or its override.
const overridden=c.load({executable:'/saved/katago',engine:'remote'},{executable:'/env/katago'});
assert.equal(overridden.executable,'/env/katago');assert.equal(overridden.remoteExecutable,'');
const kept={executable:'/saved/katago',model:'/m',config:'/c'};
c.save(kept,{executable:'/env/katago'},false,{executable:'/env/katago',model:'/m2',config:'/c2'});
assert.equal(kept.executable,'/saved/katago');assert.equal(kept.model,'/m2');
assert.equal(c.program('remote','/k','/r'),'/r');assert.equal(c.program('','/k','/r'),'/k');
assert.equal(c.program('remote','/k',undefined),'');
// Guided setup still shows your own installation while a remote engine is in use.
assert.equal(c.hasLocalSetup(settings.model,{}),true);
assert.equal(c.hasLocalSetup('',{}),false);assert.equal(c.hasLocalSetup(undefined,{model:'/env.bin.gz'}),true);
console.log('PASS: absent engine setting is local, switching keeps both setups (Guided still shows your own), remote selection keys, default names and reported engine');
