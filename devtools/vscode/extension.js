'use strict'
const v = require('vscode')
const {callAt} = require('./signature')
const { project, binary, environment, engine, plan, buildPlan, invoke } = require('./project')
const { workspace, window, languages } = v
const selector = { language: 'rustic', scheme: 'file' }

function active(doc) {
  return workspace.isTrusted && doc && !doc.isClosed && doc.uri.scheme === 'file' && doc.languageId === 'rustic'
}
function describe(doc) {
  return project(doc.uri.fsPath, workspace.getWorkspaceFolder(doc.uri)?.uri.fsPath)
}
async function dev(doc, cmd, signal) {
  if (!active(doc)) throw Error('Open a local Rustic file in a trusted workspace')
  const {root, file, profile} = describe(doc)
  const env = environment()
  const exe = binary('rustic-dev', 'RUSTIC_DEV_BIN', env)
  const argv = [cmd, '--profile', profile]
  if (cmd !== 'fmt') argv.push('--json')
  const buffer = ['fmt', 'check', 'preview'].includes(cmd)
  if (buffer) argv.push('--engine', engine(env, false), '--stdin', file)
  const {stdout, stderr, code} = await invoke({root, exe, argv, env}, buffer ? doc.getText() : '', signal)
  if (cmd === 'fmt') {
    if (code) throw Error(stderr.trim() || 'Formatter unavailable')
    return stdout
  }
  const result = JSON.parse(stdout)
  if (result.schema !== 1 || result.error) throw Error(result.error || 'Incompatible rustic-dev')
  return result
}
function signature(op) {
  return op.name + '(' + op.parameters.join(', ') + ') -> ' + op.returns
}
function docs(op) {
  const profile = op.stableAvailable === false ? ['Requires '+op.feature+'. Unavailable in stable rustic-auto 0.2.0.'] : []
  return [op.documentation, ...profile, ...op.capabilities, ...op.errors.map(x => 'Failure — ' + x)].join('\n\n')
}
function registerLanguage(add) {
  const catalogs = new Map()
  async function available(doc) {
    if (!active(doc)) return []
    const {profile} = describe(doc)
    if (!catalogs.has(profile)) {
      const result = await dev(doc, 'api')
      catalogs.set(profile, result.operations.filter(op => op.available))
    }
    return catalogs.get(profile)
  }
  add(languages.registerCompletionItemProvider(selector, {
    async provideCompletionItems(doc) {
      const ops = await available(doc)
      const items = ops.map(op => {
        const item = new v.CompletionItem(op.name, v.CompletionItemKind.Function)
        item.detail = signature(op)
        item.documentation = docs(op)
        const snippet = new v.SnippetString().appendText(op.name + '(')
        op.parameters.forEach((p, i) => {
          if (i) snippet.appendText(', ')
          snippet.appendPlaceholder(p === '&str' ? '""' : p)
        })
        item.insertText = snippet.appendText(')')
        return item
      })
      for (const [label, body] of [
        ['Rustic greeting', 'fn main() {\n    stdout(text("${1:Hello}\\n"));\n}'],
        ['Rustic argument', 'let ${1:input} = arg(${2:0});'],
        ['Rustic error', 'stderr(text("${1:Missing value}\\n"));\nstatus(1);\nreturn;']
      ]) {
        const item = new v.CompletionItem(label, v.CompletionItemKind.Snippet)
        item.insertText = new v.SnippetString(body)
        items.push(item)
      }
      return items
    }
  }))
  add(languages.registerHoverProvider(selector, {
    async provideHover(doc, pos) {
      const range = doc.getWordRangeAtPosition(pos)
      if (!range) return
      const op = (await available(doc)).find(x => x.name === doc.getText(range))
      if (op) return new v.Hover(new v.MarkdownString().appendCodeblock(signature(op), 'rust').appendText(docs(op)), range)
    }
  }))
  add(languages.registerSignatureHelpProvider(selector, {
    async provideSignatureHelp(doc, pos) {
      if (!active(doc)) return
      const call = callAt(doc.getText(new v.Range(new v.Position(0, 0), pos)))
      if (!call) return
      const op = (await available(doc)).find(x => x.name === call.name)
      if (!op) return
      const help = new v.SignatureHelp()
      const info = new v.SignatureInformation(signature(op), docs(op))
      info.parameters = op.parameters.map(t => new v.ParameterInformation(t))
      help.signatures = [info]
      help.activeParameter = call.index
      help.activeSignature = 0
      return help
    }
  }, '(', ','))
}
function activate(context) {
  const add = disposable => context.subscriptions.push(disposable)
  const output = window.createOutputChannel('Rustic')
  const problems = languages.createDiagnosticCollection('rustic')
  add(problems)
  add(output)
  const pending = new Map()
  function cancel(doc) {
    const key = doc.uri.toString()
    const old = pending.get(key)
    if (old) {
      clearTimeout(old.timer)
      old.controller.abort()
      pending.delete(key)
    }
  }
  function check(doc, delay = 0) {
    if (!active(doc)) return
    cancel(doc)
    const key = doc.uri.toString()
    const version = doc.version
    const job = {controller: new AbortController()}
    pending.set(key, job)
    const current = () => active(doc) && doc.version === version && pending.get(key) === job
    async function perform() {
      if (!current()) return
      try {
        const result = await dev(doc, 'check', job.controller.signal)
        if (!current()) return
        const position = p => new v.Position(p.line, p.character)
        problems.set(doc.uri, result.diagnostics.map(d => {
          const range = new v.Range(position(d.range.start), position(d.range.end))
          const error = new v.Diagnostic(range, [d.message, d.explanation, d.suggestion].filter(Boolean).join('\n'))
          error.code = d.code
          error.source = 'Rustic'
          return error
        }))
        return result
      } catch (e) {
        if (current()) {
          const error = new v.Diagnostic(new v.Range(0, 0, 0, 0), e.message)
          error.source = 'rustic-dev'
          problems.set(doc.uri, [error])
          output.appendLine(e.message)
        }
      } finally {
        if (pending.get(key) === job) pending.delete(key)
      }
    }
    if (delay) job.timer = setTimeout(perform, delay)
    else return perform()
  }
  async function open(doc) {
    if (!workspace.isTrusted || doc.uri.scheme !== 'file' || doc.isClosed) return
    if (active(doc)) return check(doc)
    if (doc.languageId !== 'rust') return
    try {
      if (describe(doc).declared) await languages.setTextDocumentLanguage(doc, 'rustic')
    } catch (e) { output.appendLine(e.message) }
  }
  async function edits(doc, token) {
    if (!active(doc)) return []
    const version = doc.version
    try {
      const result = await dev(doc, 'fmt')
      const text = doc.getText()
      if (token?.isCancellationRequested || !active(doc) || doc.version !== version || text === result) return []
      return [v.TextEdit.replace(new v.Range(doc.positionAt(0), doc.positionAt(text.length)), result)]
    } catch (e) {
      window.showWarningMessage('Rustic kept the original text. ' + e.message)
      return []
    }
  }
  const inspectAll = () => workspace.textDocuments.forEach(open)
  add(workspace.onDidGrantWorkspaceTrust(inspectAll))
  add(workspace.onDidOpenTextDocument(open))
  add(workspace.onDidChangeTextDocument(e => { if (e.contentChanges.length) check(e.document, 280) }))
  add(workspace.onDidSaveTextDocument(doc => { check(doc) }))
  add(workspace.onDidCloseTextDocument(doc => { cancel(doc); problems.delete(doc.uri) }))
  add(workspace.onWillSaveTextDocument(e => {
    if (active(e.document) && workspace.getConfiguration('rustic', e.document.uri).get('formatOnSave', false)) {
      e.waitUntil(edits(e.document))
    }
  }))
  add(languages.registerDocumentFormattingEditProvider(selector, {
    provideDocumentFormattingEdits: (doc, opts, token) => edits(doc, token)
  }))
  registerLanguage(add)
  for (const id of ['check', 'format', 'run', 'bytecode', 'doctor', 'preview', 'build']) {
    add(v.commands.registerCommand('rustic.' + id, async () => {
      const editor = window.activeTextEditor
      const doc = editor?.document
      if (!active(doc)) return
      try {
        if (id === 'check') {
          const result = await check(doc)
          if (result) window.setStatusBarMessage('Rustic — ' + result.diagnostics.length + ' errors', 4000)
          return result
        }
        if (id === 'format') {
          const changes = await edits(doc)
          if (changes.length && active(doc)) return editor.edit(b => b.replace(changes[0].range, changes[0].newText))
          return false
        }
        if (id === 'doctor') {
          const report = await dev(doc, 'doctor')
          output.show(true)
          output.appendLine(JSON.stringify(report, null, 2))
          return report
        }
        if (id === 'preview' && describe(doc).profile === 'inspection') {
          const report = await dev(doc, 'preview')
          output.show(true)
          output.appendLine(JSON.stringify(report, null, 2))
          return report
        }
        const build = id === 'build' || id === 'preview'
        if (build && doc.isDirty) throw Error('Save the build script first')
        if (doc.isDirty) {
          const choice = await window.showInformationMessage('Run the saved version of this script?', {modal: true}, 'Save and run')
          if (choice !== 'Save and run' || !(await doc.save())) return
        }
        if (!active(doc) || doc.isDirty || editor !== window.activeTextEditor) return
        const project = describe(doc)
        const task = build ? buildPlan(project, id === 'preview', environment())
          : plan(project, id === 'bytecode', environment())
        if (id === 'build') {
          const version = doc.version
          const question = 'Trust and execute ' + task.exe + ' build? This runs project code, including Cargo build scripts.'
          const choice = await window.showWarningMessage(question, {modal:true}, 'Build')
          if (choice !== 'Build' || !active(doc) || doc.isDirty || version !== doc.version ||
              editor !== window.activeTextEditor) return
          buildPlan(describe(doc), false, task.env)
        }
        const {engine, backend, root} = task
        const label = id === 'preview' ? 'Preview only' : backend === 'python' ? 'Python' : 'Rustic ' + engine
        output.show(true)
        output.appendLine(label + ' · ' + root + ' · ' + task.exe + ' ' + JSON.stringify(task.argv))
        const result = await invoke(task)
        output.append(result.stdout)
        output.append(result.stderr)
        output.appendLine('\n' + label + ' · exit ' + result.code)
        return { ...result, engine, backend, root }
      } catch (e) {
        output.appendLine(e.message)
        window.showErrorMessage('Rustic — ' + e.message)
      }
    }))
  }
  inspectAll()
}
module.exports = { activate }
