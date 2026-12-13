// Run with Node and sharp installed. No Android or Windows build dependencies.
const fs = require('node:fs')
const path = require('node:path')
const sharp = require('sharp')
const source = fs.readFileSync(path.join(__dirname,'display.svg'),'utf8')
const layers = [...source.matchAll(/<path stroke="(#[a-f0-9]+)" d="([^"]+)"/g)]
if (layers.length !== 4) throw Error('Check the editable SVG paths before exporting')
function write(file,data){
  const dest = path.resolve(__dirname,file)
  fs.mkdirSync(path.dirname(dest),{recursive:true})
  fs.writeFileSync(dest,data)
}
function vector(mono,adaptive){
  const size=adaptive?108:64
  // Centre the mark inside Android's circular safe zone.
  const offset=adaptive?22:0
  return `<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="${size}dp" android:height="${size}dp"
    android:viewportWidth="${size}" android:viewportHeight="${size}">
    <group android:translateX="${offset}" android:translateY="${offset}">
${layers.map(([,color,d])=>`        <path android:strokeColor="${mono?'#ffffff':color}" android:strokeWidth="4"
            android:strokeLineJoin="round" android:strokeLineCap="round"
            android:pathData="${d}"/>`).join('\n')}
    </group>
</vector>\n`
}
const res='../android/app/src/main/res/'
write(res+'drawable/display_mark.xml',vector(false,false))
write(res+'drawable/display_foreground.xml',vector(false,true))
write(res+'drawable/display_mono.xml',vector(true,true))
for(const api of [26,33]){
  write(res+'mipmap-anydpi-v'+api+'/ic_launcher.xml',`<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/display_background"/>
    <foreground android:drawable="@drawable/display_foreground"/>${api===33?'\n    <monochrome android:drawable="@drawable/display_mono"/>':''}
</adaptive-icon>\n`)
}
async function render(size,compact=false){
  const svg=compact ? source.replace('stroke-width="4"','stroke-width="5"').replace(layers[3][0]+'/>','') : source
  return sharp(Buffer.from(svg),{density:576}).resize(size,size).png().toBuffer()
}
async function ico(sizes,compact){
  const header=Buffer.alloc(6+16*sizes.length)
  header.writeUInt16LE(1,2)
  header.writeUInt16LE(sizes.length,4)
  let offset=header.length
  const parts=[header]
  for(const [i,size] of sizes.entries()){
    const png=await render(size,compact || size<=24)
    const pos=6+16*i
    header[pos]=header[pos+1]=size%256
    header.writeUInt16LE(1,pos+4)
    header.writeUInt16LE(32,pos+6)
    header.writeUInt32LE(png.length,pos+8)
    header.writeUInt32LE(offset,pos+12)
    parts.push(png)
    offset+=png.length
  }
  return Buffer.concat(parts)
}
async function main(){
  const app=await ico([16,20,24,32,40,48,64,128,256],false)
  write('windows/app.ico',app)
  write('windows/tray.ico',await ico([16,20,24,28,32,40,48,64],true))
  for(const [density,size] of Object.entries({mdpi:48,hdpi:72,xhdpi:96,xxhdpi:144,xxxhdpi:192})){
    write(res+'mipmap-'+density+'/ic_launcher.png',await render(size))
  }
}
main().catch(error=>{console.error(error);process.exitCode=1})
