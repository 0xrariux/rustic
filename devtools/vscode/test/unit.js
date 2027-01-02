'use strict'
const {test} = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const vm = require('node:vm')
const {project, plan, invoke, binary} = require('../project')

function folder(t) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'Rustic 🍊 '))
  t.after(() => fs.rmSync(root, {recursive:true, force:true}))
  return root
}
test('exact paths, grant lists and no shell interpolation', async t => {
  const root = folder(t)
  const file = path.join(root, 'demo.rs')
  const args = ['$(touch unexpected)', 'x y', '; ls']
  const config = {scripts:{'demo.rs':{args, stream:['in'], write:['ok']}}}
  fs.writeFileSync(path.join(root,'.rustic.json'), JSON.stringify(config))
  assert(!project(path.join(root,'sub/demo.rs'),root).declared)
  const p = project(file, root)
  const task = plan(p, false, {})
  assert.deepEqual(task.argv, ['run',file,'--engine','ast','--stream','in','--write','ok','--',...args])
  assert.equal(binary('rustic-dev','RUSTIC_DEV_BIN',{PATH:'/usr/bin'}),path.join(os.homedir(),'.local/bin/rustic-dev'))
  const r = await invoke({...task,exe:process.execPath,argv:['-e','console.log(JSON.stringify(process.argv.slice(1)))',...args]})
  assert.deepEqual(JSON.parse(r.stdout),args)
  assert(!fs.existsSync(path.join(root,'unexpected')))
  p.rule.command = '../elsewhere'
  assert.throws(() => plan(p,false,{}))
})
test('launcher backend precedence, malformed selectors and capacity protection', t => {
  const root = folder(t)
  fs.mkdirSync(path.join(root,'calculs'))
  fs.writeFileSync(path.join(root,'calculs/capacite'),'')
  const p = project(path.join(root,'calculs/capacite.rs'),root)
  const cfg = path.join(root,'.rustic-backend')
  fs.writeFileSync(cfg,'python\n')
  const task = plan(p,true,{})
  assert.equal(task.engine,null)
  assert.equal(task.backend,'python')
  assert.equal(task.root,root)
  assert.deepEqual(task.argv,['--check'])
  assert.equal(plan(p,false,{RUSTIC_BACKEND:'rustic',RUSTIC_ENGINE:'bytecode'}).engine,'bytecode')
  for (const value of ['','typo','python\n\n','rustic\npython']) {
    fs.writeFileSync(cfg,value)
    assert.throws(() => plan(p,false,{}))
  }
  fs.unlinkSync(cfg)
  fs.symlinkSync('missing',cfg)
  assert.throws(() => plan(p,false,{}))
  assert.throws(() => plan(p,false,{RUSTIC_BACKEND:'rustic',RUSTIC_ENGINE:'typo'}))
})

function fakeHost(isTrusted, dirty = false) {
  const doc = {languageId:'rustic', uri:{scheme:'file', fsPath:'/demo.rs'},isDirty:dirty}
  const handlers = {}, commands = {}
  let calls = 0
  const register = name => value => { handlers[name]=value }
  const v = {
    workspace: {
      isTrusted, textDocuments:[doc], getWorkspaceFolder:() => undefined,
      onDidOpenTextDocument:register('open'), onDidChangeTextDocument:register('change'),
      onDidCloseTextDocument:register('close'), onDidSaveTextDocument:register('save'),
      onDidGrantWorkspaceTrust:register('trust'), onWillSaveTextDocument:register('willSave')
    },
    window: {createOutputChannel:() => ({}), activeTextEditor:{document:doc}, showInformationMessage:async () => undefined},
    languages: {createDiagnosticCollection:() => ({}),registerCompletionItemProvider:() => {},
      registerHoverProvider:() => {}, registerSignatureHelpProvider:() => {},
      registerDocumentFormattingEditProvider:(_,provider) => {handlers.format=provider}},
    commands: {registerCommand:(id,fn) => {commands[id]=fn}}
  }
  const context = { module:{exports:{}}, require(name) {
    if (name==='vscode') return v
    const blocked = () => {calls++;throw Error('Unexpected call')}
    return {invoke:blocked,project:blocked,binary:blocked,environment:blocked}
  }}
  vm.runInNewContext(fs.readFileSync(require.resolve('../extension'),'utf8'),context)
  context.module.exports.activate({subscriptions:[]})
  v.workspace.isTrusted=isTrusted
  return {commands,handlers,doc,calls:()=>calls,v}
}
test('restricted mode ignores even programmatic requests and save hooks', async () => {
  const {commands,handlers,doc,calls} = fakeHost(false)
  for(const fn of Object.values(commands)) await fn()
  handlers.open(doc)
  handlers.save(doc)
  handlers.change({document:doc,contentChanges:[{}]})
  handlers.willSave({document:doc,waitUntil:assert.fail})
  await handlers.format.provideDocumentFormattingEdits(doc)
  assert.equal(calls(),0)
})
test('cancelling an unsaved run does not read project commands', async () => {
  const {commands,v,calls} = fakeHost(false,true)
  v.workspace.isTrusted=true
  await commands['rustic.run']()
  await commands['rustic.bytecode']()
  assert.equal(calls(),0)
})

test('multiline and nested signatures use UTF-16 offsets, literals and nested comments', () => {
  const {callAt} = require('../signature')
  const outer = 'bundle_copy /* , */ (\r\n"🍊,)", // ,)\r\n'
  assert.deepEqual(callAt(outer), {name:'bundle_copy', index:1})
  assert.deepEqual(callAt(outer+' nested("a,\\\"(", /* ) /* ) */ */ '), {name:'nested', index:1})
  assert.deepEqual(callAt(outer+' nested(1,2) /*,(*/'), {name:'bundle_copy', index:1})
  assert.deepEqual(callAt('a(r##"a,)"##, (1, 2), [4,5], { x(3,4) }'), {name:'a',index:3})
  assert.equal(callAt(outer + ' "open, '), undefined)
  assert.equal(callAt(outer + ' // comment'), undefined)
  assert.equal(callAt(outer + ' /* open'), undefined)
  assert.equal(callAt(outer + '1)'), undefined)
})
test('preview never delegates to project launchers and ordinary Run cannot grant a build', t => {
  const root = folder(t)
  const {buildPlan} = require('../project')
  const env = {RUSTIC_BUILD_HOST:'/tmp/candidate', RUSTIC_ENGINE:'bytecode', RUSTIC_BACKEND:'python'}
  const file = path.join(root,'build.rs')
  const p = {file, root, profile:'macos-build', declared:true, rule:{command:'fake'}}
  assert.throws(() => plan(p,false,env))
  assert.throws(() => buildPlan(p,true,{}))
  assert.throws(() => buildPlan({...p,declared:false}, true,env))
  const preview = buildPlan(p,true,env)
  assert.equal(preview.exe,env.RUSTIC_BUILD_HOST)
  assert.deepEqual(preview.argv,['preview',file,'--engine','bytecode'])
  fs.writeFileSync(file,'')
  const launcher = path.join(root,'build')
  fs.symlinkSync(process.execPath,launcher)
  assert.throws(() => buildPlan(p,false,env))
  fs.unlinkSync(launcher)
  fs.writeFileSync(launcher,'')
  const task = buildPlan(p,false,env)
  assert.equal(task.env.RUSTIC_BACKEND,'rustic')
  assert.equal(task.exe,launcher)
  assert.deepEqual(task.argv,['build'])
  assert.equal(env.RUSTIC_BACKEND,'python')
})
test('inspection does not inherit build or ordinary run permissions', t => {
  const root = folder(t)
  const p = {file: path.join(root,'check.rs'), root, profile:'inspection', declared:true, rule:{command:'fake'}}
  assert.throws(() => plan(p,false,{}), /static Preview/)
  assert.throws(() => plan(p,true,{}), /static Preview/)
  assert.throws(() => require('../project').buildPlan(p,false,{}))
})
