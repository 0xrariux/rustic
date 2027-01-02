'use strict'
// Generate the guide from the exact profile the companion supplies to VS Code.
const {execFileSync} = require('node:child_process')
const path = require('node:path')
const host = process.argv[2]
if (!host) throw Error('Pass the candidate rustic-dev executable path')
const profile = process.argv[3] || 'macos-build'
if (!['macos-build', 'inspection'].includes(profile)) throw Error('Unknown profile')
const data = JSON.parse(execFileSync(path.resolve(host), ['api','--profile',profile,'--json']))
const operations = data.operations.filter(op => op.feature === profile)
if (!operations.length) throw Error('No build operations')
if (profile === 'inspection') {
  console.log('# Inspection operations\n')
  console.log('Generated with `node devtools/build-api.js devtools/target/release/rustic-dev inspection`.\n')
  console.log('Use `rustic-dev preview --profile inspection FILE` for a static list of calls. See the [example and limits](../examples/automation/inspection/).\n')
} else {
console.log('# macOS build operations\n')
console.log('Generated with `node devtools/build-api.js devtools/target/release/rustic-dev`.\n')
console.log('Select `macos-build` for static checking. Stable rustic-auto 0.2.0 lacks these operations.')
console.log('See the [local build example](../examples/automation/macos/) for explicit tool and output grants.')
console.log('A preview can use memory operations and produce text. It cannot run project tools or write files.')
console.log('External actions also fail on cancellation, timeout, nonzero exit or output overflow.\n')
}
for (const op of operations) {
  console.log('## `' + op.name + '(' + op.parameters.join(', ') + ') -> ' + op.returns + '`\n')
  console.log(op.documentation + '\n')
  console.log('- Access · ' + op.capabilities.map(x => '`' + x + '`').join(', '))
  console.log('- Errors · ' + op.errors.join(', '))
  if (op !== operations.at(-1)) console.log()
}
