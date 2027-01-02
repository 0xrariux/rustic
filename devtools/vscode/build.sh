#!/bin/sh
set -eu
cd "$(dirname "$0")"
mkdir -p ../dist
out=$(cd ../dist && pwd)/rustic-dev.vsix
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/extension"
cp package.json extension.js project.js signature.js language.json syntax.json README.md ../../LICENSE-MIT ../../LICENSE-APACHE "$stage/extension/"
node --check extension.js
node --check project.js
node --check signature.js
node - "$stage" <<'NODE'
const fs = require('node:fs')
const p = require('./package.json')
const write = (name, data) => fs.writeFileSync(process.argv[2] + '/' + name, data)
write('[Content_Types].xml', `<?xml version="1.0" encoding="utf-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="json" ContentType="application/json"/>
  <Default Extension="js" ContentType="application/javascript"/>
  <Default Extension="md" ContentType="text/markdown"/>
  <Default Extension="vsixmanifest" ContentType="text/xml"/>
  <Override PartName="/extension/LICENSE-MIT" ContentType="text/plain"/>
  <Override PartName="/extension/LICENSE-APACHE" ContentType="text/plain"/>
</Types>`)
write('extension.vsixmanifest', `<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011">
  <Metadata>
    <Identity Language="en-US" Id="${p.name}" Version="${p.version}" Publisher="${p.publisher}"/>
    <DisplayName>${p.displayName}</DisplayName>
    <Description>${p.description}</Description>
    <Categories>${p.categories.join(',')}</Categories>
    <Properties>
      <Property Id="Microsoft.VisualStudio.Code.Engine" Value="${p.engines.vscode}"/>
      <Property Id="Microsoft.VisualStudio.Code.ExtensionKind" Value="workspace"/>
    </Properties>
  </Metadata>
  <Installation><InstallationTarget Id="Microsoft.VisualStudio.Code"/></Installation>
  <Dependencies/>
  <Assets>
    <Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true"/>
    <Asset Type="Microsoft.VisualStudio.Services.Content.Details" Path="extension/README.md" Addressable="true"/>
  </Assets>
</PackageManifest>`)
NODE
(cd "$stage" && zip -qX package.zip '[Content_Types].xml' extension.vsixmanifest extension/*)
mv "$stage/package.zip" "$out"
printf '%s\n' "$out"
