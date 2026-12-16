import {readFileSync, writeFileSync, mkdirSync, existsSync, copyFileSync, readdirSync} from 'node:fs';
import assert from 'node:assert/strict';
const read = path => readFileSync(path,'utf8');
const version = JSON.parse(read('package.json')).version;
const topics = JSON.parse(read('docs/help/topics.json'));
const ids = new Set(topics.map(t=>t.id));
assert.equal(ids.size,topics.length,'Duplicate topic');
const required = 'start install finder extract batch create split edit nested checksums limits recovery formats shortcuts faq troubleshooting support';
for(const id of required.split(' ')) assert(ids.has(id),id);
const escape = text => text.replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;');
const link = id => {
  assert(ids.has(id),'Unknown Help topic '+id);
  return '<a href="#'+id+'">'+escape(topics.find(t=>t.id===id).title)+'</a>';
};
const matrix = read('docs/SUPPORTED_FORMATS.md').split('\n').filter(s=>s.startsWith('|')).map(line=>line.slice(1,-1).split('|').map(s=>escape(s.trim().replaceAll('`',''))));
assert(matrix.length>15 && matrix.every(r=>r.length===matrix[0].length));
const row = (cells,tag) => '<tr>'+cells.map(v=>'<'+tag+'>'+v+'</'+tag+'>').join('')+'</tr>';
const table = '<table class="matrix"><thead>'+row(matrix[0],'th')+'</thead><tbody>'+matrix.slice(2).map(r=>row(r,'td')).join('\n')+'</tbody></table>';
const images = new Set();
// Deliberately small Markdown subset. All prose is escaped. Only manifest
// identifiers can produce local links or images. External links are fixed below.
function article(t, web){
  assert(/^[a-z-]+$/.test(t.id));
  const lines=read('docs/help/'+t.id+'.md').trim().split('\n');
  assert.equal(lines.shift(),'# '+t.title);
  let body='',list='';
  function endList(){ if(list) body+='</'+list+'>'; list=''; }
  for(const line of lines){
    const kind = /^\d+\. /.test(line)?'ol':line.startsWith('- ')?'ul':'';
    if(kind!==list){endList(); if(kind)body+='<'+kind+'>';list=kind;}
    if(kind){body+='<li>'+escape(line.replace(/^(-|\d+\.) /,''))+'</li>';continue;}
    if(!line)continue;
    const image=/^!\[([a-z-]+)\]$/.exec(line)?.[1];
    if(image){
      assert(t.images?.[image] && !images.has(image),'Missing or duplicate image '+image);
      images.add(image);
      assert(existsSync('website/assets/help/'+image+'.png'),image);
      body+='<img loading="lazy" src="assets/help/'+image+'.png" alt="'+escape(t.images[image])+'">';
    } else if(line.startsWith('## '))body+='<h2>'+escape(line.slice(3))+'</h2>';
    else body+='<p>'+escape(line)+'</p>';
  }
  endList();
  if(t.id==='formats')body+='<div class="scroll" tabindex="0" role="region" aria-label="Format capabilities">'+table+'</div>';
  if(web && t.id==='support')body+='<p><a href="https://github.com/gg333/archi/issues">Report a bug or request a feature on GitHub ↗</a></p><p><a href="https://github.com/gg333/archi/security/advisories/new">Private vulnerability report on GitHub ↗</a></p>';
  if(web && t.id==='limits')body+='<a href="security.html">Security</a> · <a href="privacy.html">Privacy</a>';
  if(web && t.id==='install')body+='<a href="https://github.com/gg333/archi/releases/latest">Official downloads on GitHub ↗</a>';
  return '<article id="'+t.id+'" data-aliases="'+escape(t.aliases)+'"><small>Archi '+version+' · Mac user guide</small><h1 tabindex="-1">'+escape(t.title)+'</h1>'+body+'<footer><h2>Related topics</h2>'+t.related.map(link).join('')+'</footer></article>';
}
function page(web){
  images.clear();
  return `<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Help &amp; Support — Archi</title>
<meta name="description" content="Learn to open, create and recover archives, set Finder defaults and troubleshoot Archi for macOS.">
<link rel="stylesheet" href="assets/help/guide.css">
<script defer src="assets/help/guide.js"></script></head>
<body>
<header><strong>Archi Help</strong>${web?'<a href="index.html">Website</a>':''}
<button id="browse">Topics</button><button id="back" aria-label="Back">←</button><button id="forward" aria-label="Forward">→</button></header>
<aside><input id="search" type="search" placeholder="Search Help" aria-label="Search Help" autocomplete="off">
<div id="results" role="status">User guide</div><p hidden id="empty">No matching topics. Try ZIP, password or recovery.</p>
<nav aria-label="Topics">${topics.map(t=>link(t.id)).join('\n')}</nav></aside>
<main>${topics.map(t=>article(t,web)).join('\n')}</main>
</body></html>\n`;
}
function output(path,data){
  if(process.argv.includes('--check'))assert(read(path)===data,'Run pnpm help:generate to refresh '+path);
  else writeFileSync(path,data);
}
for(const path of ['src/App.tsx',...readdirSync('src/components').filter(s=>s.endsWith('.tsx')).map(s=>'src/components/'+s)]){
  for(const [,id] of read(path).matchAll(/<HelpLink topic="([^"]+)"/g))link(id);
}
if(process.argv.includes('--offline')){
  mkdirSync('public/assets/help',{recursive:true});
  writeFileSync('public/help.html',page(false));
  for(const ext of ['css','js'])copyFileSync('docs/help/guide.'+ext,'public/assets/help/guide.'+ext);
  for(const name of images)copyFileSync('website/assets/help/'+name+'.png','public/assets/help/'+name+'.png');
} else {
  output('website/help.html',page(true));
  for(const ext of ['css','js'])output('website/assets/help/guide.'+ext,read('docs/help/guide.'+ext));
  const formats=read('website/formats.html');
  assert(formats.includes('<table class="matrix">'));
  output('website/formats.html',formats.replace(/<table class="matrix">[\s\S]*?<\/table>/,table));
  for(const file of readdirSync('website').filter(n=>n.endsWith('.html'))){
    for(const [,url] of read('website/'+file).matchAll(/(?:href|src)="([^"]+)"/g)){
      if(/^(https:|mailto:)/.test(url))continue;
      const [path,anchor]=url.split('#');
      const dest='website/'+(path.split('?')[0]||file);
      assert(existsSync(dest),url);
      if(anchor)assert(read(dest).includes('id="'+anchor+'"'),file+' '+url);
    }
  }
}
console.log('Verified '+topics.length+' topics and '+images.size+' illustrations for '+version);
