import http from "node:http";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { createHash } from "node:crypto";
// Asset-only authoring tool: no simulation dispatch or remote generation.
const { values } = parseArgs({
  options: {
    input: { type: "string" },
    output: { type: "string" },
    playwright: {
      type: "string",
      default:
        "/Users/rohanparmar/Desktop/videos/engram-swarm-v2/node_modules/playwright/index.mjs",
    },
  },
});
if (!values.input || !values.output)
  throw Error("Pass --input original-base_visual.glb --output new-directory");
const { chromium } = await import(values.playwright);
const root = resolve(values.output);
await mkdir(root, { recursive: true });
const three = fileURLToPath(
  new URL("../../../ui/swarm/node_modules/three", import.meta.url),
);
const componentFile = fileURLToPath(
  new URL("./industrial-forklift-components.json", import.meta.url),
);
const original = await readFile(resolve(values.input));
if (
  createHash("sha256").update(original).digest("hex") !==
  "0e6c98bca069c38cbe73a8623d28e21c6492949760140253975217210d0ed03a"
)
  throw Error("Unreviewed original");
const html = `<script type="importmap">{"imports":{"three":"/three/build/three.module.js","three/addons/":"/three/examples/jsm/"}}</script><script type="module">
import * as THREE from 'three';import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';import {GLTFExporter} from 'three/addons/exporters/GLTFExporter.js';
const source=(await new GLTFLoader().loadAsync('/asset.glb')).scene;source.updateMatrixWorld(true);const mesh=source.children[0],geo=mesh.geometry;const parts=await(await fetch('/parts.json')).json();
const filmMatrix=new THREE.Matrix4().makeRotationY(Math.PI).multiply(new THREE.Matrix4().makeRotationX(-Math.PI/2)).multiply(mesh.matrixWorld);
const root=new THREE.Group();root.name='industrial-carrier';root.userData={source:'OpenRobotics Fuel Forklift v1, Cole Biesemeyer, CC BY 4.0',sourceSha256:'0e6c98bca069c38cbe73a8623d28e21c6492949760140253975217210d0ed03a',adaptation:'Whole disconnected original geometry islands grouped into wheel and carriage joints. Native machinery dimensions retained; operator seat/steering/controls removed and an authored sealed controller enclosure plus roof camera/lidar pod added. Rear axle datum raised 0.0157103m for grounded rear tyres. Y-up/Z-forward. No hardware control evidence.'};
const removed=[0,10,11,12,13,23,28,29,36,37,38,41,43,46,52,53,56,57,79,82,83,101,108,118,119,120];const used=new Set(removed);const audit={groups:[],removedOperatorParts:removed,removedSourceTriangles:removed.reduce((n,i)=>n+parts[i].triangles,0)};
function subset(name,ids,pivot=[0,0,0]){ids.forEach(i=>{if(used.has(i))throw Error('Duplicate part');used.add(i)});const faces=ids.flatMap(i=>parts[i].face_indices);const sourceIndices=faces.flatMap(f=>[geo.index.getX(f*3),geo.index.getX(f*3+1),geo.index.getX(f*3+2)]);const unique=[...new Set(sourceIndices)],mapping=new Map(unique.map((v,i)=>[v,i]));const g=new THREE.BufferGeometry();for(const[name,attr]of Object.entries(geo.attributes)){const a=new Float32Array(unique.length*attr.itemSize);unique.forEach((v,i)=>{for(let k=0;k<attr.itemSize;k++)a[i*attr.itemSize+k]=attr.array[v*attr.itemSize+k]});g.setAttribute(name,new THREE.BufferAttribute(a,attr.itemSize))}g.setIndex(sourceIndices.map(i=>mapping.get(i)));g.applyMatrix4(filmMatrix);g.translate(-pivot[0],-pivot[1],-pivot[2]);const m=new THREE.Mesh(g,mesh.material);m.name=name;m.position.set(...pivot);root.add(m);audit.groups.push({name,parts:ids,triangles:faces.length,pivot});return m;}
const specs=[['front-left-wheel',[5,8],8],['front-right-wheel',[7,9],9],['rear-left-wheel',[2,4],4],['rear-right-wheel',[3,6],6]];
for(const[name,ids,tire]of specs){const t=parts[tire],pivot=t.center,radius=(t.max[1]-t.min[1])/2;const wheel=subset(name,ids,pivot);wheel.position.y=radius;wheel.userData={radius,sourcePivot:pivot,groundContactCorrection:radius-pivot[1],axis:'X'};}
const carriageIds=[16,17,39,40,42,59,61,64,70,109,121,122,126,127];const carriage=subset('fork-carriage',carriageIds,[0,0.16618359548736802,1.6848948]);carriage.userData={deckHeight:0.16618359548736802,minDeckHeight:0.16618359548736802,maxDeckHeight:.96,forkCenterX:.263007,tineWidth:.127,tineZ:[1.075,2.294494408314449]};
const rearAxle=subset('rear-axle',[15,89,90,103,105]);rearAxle.position.y+=.015710284437670145;
for(const[name,ids,reference]of[['rear-left-knuckle',[24,54,68,94,95],68],['rear-right-knuckle',[25,55,74,97,98],74]]){const knuckle=subset(name,ids,parts[reference].center);knuckle.position.y+=.015710284437670145;}
subset('chassis',parts.map((_,i)=>i).filter(i=>!used.has(i)));
const dark=new THREE.MeshStandardMaterial({color:0x21292d,metalness:.2,roughness:.45}),ivory=new THREE.MeshStandardMaterial({color:0xe5e3da,metalness:.15,roughness:.4}),glass=new THREE.MeshStandardMaterial({color:0x101f29,metalness:.3,roughness:.14});
const retrofit=new THREE.Group();retrofit.name='authored-unmanned-retrofit';root.add(retrofit);
function part(geo,material,position){const m=new THREE.Mesh(geo,material);m.position.set(...position);retrofit.add(m);return m;}
part(new THREE.BoxGeometry(.53,.30,.43),ivory,[0,1.10,-.2]);part(new THREE.BoxGeometry(.56,.02,.46),dark,[0,1.26,-.2]);
for(const x of[-.21,.21])for(const z of[-.34,-.06])part(new THREE.CylinderGeometry(.014,.014,.022,12),dark,[x,1.278,z]);
part(new THREE.BoxGeometry(.3,.055,.32),dark,[0,2.135,.04]);part(new THREE.BoxGeometry(.27,.115,.22),ivory,[0,2.21,.055]);
for(const x of[-.078,.078]){const lens=part(new THREE.CylinderGeometry(.025,.025,.025,24),glass,[x,2.21,.178]);lens.rotation.x=Math.PI/2;}
part(new THREE.CylinderGeometry(.065,.065,.065,32),dark,[0,2.298,.055]);
const anchor=new THREE.Object3D();anchor.name='load-support-anchor';carriage.add(anchor);
root.updateMatrixWorld(true);audit.bounds=new THREE.Box3().setFromObject(root);audit.triangles=audit.groups.reduce((n,x)=>n+x.triangles,0);if(audit.triangles+audit.removedSourceTriangles!==15492)throw Error('Triangle loss');audit.totalTriangles=0;root.traverse(o=>{if(o.isMesh)audit.totalTriangles+=(o.geometry.index?o.geometry.index.count:o.geometry.attributes.position.count)/3});
const data=await new GLTFExporter().parseAsync(root,{binary:true,onlyVisible:false});await fetch('/save.glb',{method:'POST',body:data});await fetch('/save.json',{method:'POST',body:JSON.stringify(audit,null,2)});window.ready=true;
</script>`;
const server = http.createServer(async (req, res) => {
  try {
    const u = new URL(req.url, "http://localhost");
    if (req.method === "POST") {
      let b = [];
      for await (const c of req) b.push(c);
      await writeFile(
        root +
          (u.pathname === "/save.glb"
            ? "/forklift-rig.glb"
            : "/rig-audit.json"),
        Buffer.concat(b),
      );
      res.end("ok");
      return;
    }
    let b,
      type = "text/javascript";
    if (u.pathname === "/") {
      b = Buffer.from(html);
      type = "text/html";
    } else if (u.pathname === "/asset.glb") {
      b = original;
      type = "model/gltf-binary";
    } else if (u.pathname === "/parts.json") {
      b = await readFile(componentFile);
      type = "application/json";
    } else if (u.pathname.startsWith("/three/"))
      b = await readFile(three + u.pathname.slice(6));
    else {
      res.writeHead(404).end();
      return;
    }
    res.writeHead(200, { "Content-Type": type });
    res.end(b);
  } catch (e) {
    res.writeHead(500).end(e.message);
  }
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const browser = await chromium.launch({ channel: "chrome", headless: true });
try {
  const page = await browser.newPage();
  page.on("pageerror", (e) => console.error(e));
  await page.goto("http://127.0.0.1:" + server.address().port);
  await page.waitForFunction(() => window.ready, { timeout: 60000 });
} finally {
  await browser.close();
  server.close();
}
const derived = await readFile(root + "/forklift-rig.glb");
console.log(
  JSON.stringify({
    bytes: derived.length,
    sha256: createHash("sha256").update(derived).digest("hex"),
  }),
);
