const fs=require('node:fs');
fs.mkdirSync('dist',{recursive:true});
for(const name of ['desktop.js','style.css'])fs.copyFileSync('../recovered/'+name,'dist/'+name);
fs.writeFileSync('dist/index.html','<!doctype html><html lang="vi"><head><meta charset="utf-8"><title>QuestLens</title><link rel="stylesheet" href="/style.css"></head><body><div id="root"></div><script type="module" src="/desktop.js"></script></body></html>');
