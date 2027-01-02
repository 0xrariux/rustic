'use strict'

// Offsets are UTF-16 indices, as in TextDocument.offsetAt. Only examine the
// prefix ending at the cursor. A comma belongs to the innermost delimiter.
function callAt(text) {
  const stack = []
  const open = {'(': ')', '[': ']', '{': '}'}
  let name = ''
  let i = 0
  while (i < text.length) {
    const c = text[i]
    if (/\s/.test(c)) { i++; continue }
    if (text.startsWith('//', i)) {
      i = text.indexOf('\n', i + 2)
      if (i < 0) return
      continue
    }
    if (text.startsWith('/*', i)) {
      i += 2
      let level = 1
      while (i < text.length && level) {
        if (text.startsWith('/*', i)) { level++; i += 2 }
        else if (text.startsWith('*/', i)) { level--; i += 2 }
        else i++
      }
      if (level) return
      continue
    }
    if (c === 'r' && (text[i+1] === '#' || text[i+1] === '"')) {
      let j = i + 1
      while (text[j] === '#') j++
      if (text[j] === '"') {
        const end = '"' + text.slice(i+1, j)
        const close = text.indexOf(end, j+1)
        if (close < 0) return
        i = close + end.length
        name = ''
        continue
      }
    }
    if (c === '"' || c === "'") {
      i++
      while (i < text.length && text[i] !== c) i += text[i] === '\\' ? 2 : 1
      if (i >= text.length) return
    } else if (/[A-Za-z_]/.test(c)) {
      const start = i++
      while (i < text.length && /\w/.test(text[i])) i++
      name = text.slice(start, i)
      continue
    } else if (open[c]) {
      stack.push({end:open[c], name:c === '(' ? name : '', index:0})
    } else if (')]}'.includes(c)) {
      if (stack.pop()?.end !== c) return
    } else if (c === ',' && stack.length) {
      stack.at(-1).index++
    }
    name = ''
    i++
  }
  for (let k = stack.length - 1; k >= 0; k--) {
    const {name, index} = stack[k]
    if (name) return {name, index}
  }
}
module.exports = {callAt}
