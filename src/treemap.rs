//! Squarified treemap layout and the self-contained interactive HTML report.

use crate::render::human;
use crate::scan::Node;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn area(&self) -> f64 {
        self.w * self.h
    }
}

/// Squarified treemap (Bruls, Huizing, van Wijk). `sizes` must be sorted descending.
/// Returns one rectangle per size, in the same order, tiling `r` exactly.
pub fn squarify(sizes: &[f64], r: Rect) -> Vec<Rect> {
    let total: f64 = sizes.iter().sum();
    if sizes.is_empty() || total <= 0.0 || r.area() <= 0.0 {
        return sizes.iter().map(|_| Rect { x: r.x, y: r.y, w: 0.0, h: 0.0 }).collect();
    }
    let scale = r.area() / total;
    let areas: Vec<f64> = sizes.iter().map(|s| s * scale).collect();
    let mut out = Vec::with_capacity(sizes.len());
    let mut rect = r;
    let mut i = 0;
    while i < areas.len() {
        let short = rect.w.min(rect.h);
        let mut j = i + 1;
        let mut best = worst(&areas[i..j], short);
        while j < areas.len() {
            let w = worst(&areas[i..=j], short);
            if w > best {
                break;
            }
            best = w;
            j += 1;
        }
        rect = layout_row(&areas[i..j], rect, &mut out);
        i = j;
    }
    out
}

fn worst(row: &[f64], short: f64) -> f64 {
    let s: f64 = row.iter().sum();
    if s <= 0.0 || short <= 0.0 {
        return f64::INFINITY;
    }
    let max = row.iter().cloned().fold(0.0, f64::max);
    let min = row.iter().cloned().fold(f64::INFINITY, f64::min).max(1e-12);
    let s2 = s * s;
    let w2 = short * short;
    (w2 * max / s2).max(s2 / (w2 * min))
}

/// Lay a row along the shorter side; returns the remaining free rectangle.
fn layout_row(row: &[f64], r: Rect, out: &mut Vec<Rect>) -> Rect {
    let s: f64 = row.iter().sum();
    if r.w >= r.h {
        // column on the left
        let cw = if r.h > 0.0 { s / r.h } else { 0.0 };
        let mut y = r.y;
        for a in row {
            let h = if cw > 0.0 { a / cw } else { 0.0 };
            out.push(Rect { x: r.x, y, w: cw, h });
            y += h;
        }
        Rect { x: r.x + cw, y: r.y, w: (r.w - cw).max(0.0), h: r.h }
    } else {
        let rh = if r.w > 0.0 { s / r.w } else { 0.0 };
        let mut x = r.x;
        for a in row {
            let w = if rh > 0.0 { a / rh } else { 0.0 };
            out.push(Rect { x, y: r.y, w, h: rh });
            x += w;
        }
        Rect { x: r.x, y: r.y + rh, w: r.w, h: (r.h - rh).max(0.0) }
    }
}

/// Flattened node for the HTML view: [name, size, parent, is_dir, files].
#[derive(Serialize)]
struct ViewNode(String, u64, i64, u8, u64);

/// A laid-out rectangle: [node id, x, y, w, h, nesting level].
type LayoutRect = (usize, f32, f32, f32, f32, u8);

#[derive(Serialize)]
struct ViewData {
    root: String,
    total: u64,
    mode: &'static str,
    generated: String,
    w: f64,
    h: f64,
    nodes: Vec<ViewNode>,
    /// For each directory id: rects [id, x, y, w, h, level]
    layouts: Vec<(usize, Vec<LayoutRect>)>,
}

pub const VIEW_W: f64 = 1200.0;
pub const VIEW_H: f64 = 720.0;

/// Copy of the tree keeping at most `max_children` children per directory and only
/// entries of at least `min_size` bytes; the rest is merged into one entry per directory.
pub fn view_tree(n: &Node, apparent: bool, min_size: u64, max_children: usize, depth: usize) -> Node {
    let mut out = Node { children: Vec::new(), ..n.clone() };
    if !n.is_dir || depth == 0 {
        return out;
    }
    let mut kids: Vec<&Node> = n.children.iter().collect();
    kids.sort_by_key(|c| std::cmp::Reverse(c.size(apparent)));
    let mut other = Node { name: String::new(), apparent: 0, allocated: 0, is_dir: false, files: 0, mtime: 0, children: vec![] };
    let mut other_count = 0u64;
    for (i, c) in kids.iter().enumerate() {
        let sz = c.size(apparent);
        if sz == 0 {
            continue;
        }
        if i < max_children && sz >= min_size {
            out.children.push(view_tree(c, apparent, min_size, max_children, depth - 1));
        } else {
            other.apparent += c.apparent;
            other.allocated += c.allocated;
            other.files += if c.is_dir { c.files } else { 1 };
            other_count += 1;
        }
    }
    if other_count > 0 {
        other.name = format!("({other_count} smaller items)");
        out.children.push(other);
    }
    out
}

fn flatten(n: &Node, parent: i64, apparent: bool, nodes: &mut Vec<ViewNode>, ids: &mut Vec<Vec<usize>>) -> usize {
    let id = nodes.len();
    nodes.push(ViewNode(n.name.clone(), n.size(apparent), parent, n.is_dir as u8, if n.is_dir { n.files } else { 1 }));
    ids.push(Vec::new());
    let kids: Vec<usize> = n.children.iter().map(|c| flatten(c, id as i64, apparent, nodes, ids)).collect();
    ids[id] = kids;
    id
}

const HEADER: f64 = 15.0;
const PAD: f64 = 2.0;

fn layout_children(kids: &[usize], nodes: &[ViewNode], r: Rect) -> Vec<(usize, Rect)> {
    let sizes: Vec<f64> = kids.iter().map(|k| nodes[*k].1 as f64).collect();
    kids.iter().cloned().zip(squarify(&sizes, r)).collect()
}

/// Build the self-contained HTML treemap report.
pub fn html_report(root: &Node, apparent: bool) -> String {
    // keep roughly the 20k largest-looking entries: anything below 1/20000 of the total is folded
    let view = view_tree(root, apparent, (root.size(apparent) / 20_000).max(1), 150, 64);
    let mut nodes = Vec::new();
    let mut kids = Vec::new();
    flatten(&view, -1, apparent, &mut nodes, &mut kids);
    let full = Rect { x: 0.0, y: 0.0, w: VIEW_W, h: VIEW_H };
    let mut layouts = Vec::new();
    for (id, ks) in kids.iter().enumerate() {
        if ks.is_empty() {
            continue;
        }
        let mut rects = Vec::new();
        for (cid, r) in layout_children(ks, &nodes, full) {
            rects.push((cid, r.x as f32, r.y as f32, r.w as f32, r.h as f32, 1u8));
            let inner = Rect { x: r.x + PAD, y: r.y + HEADER, w: r.w - 2.0 * PAD, h: r.h - HEADER - PAD };
            if !kids[cid].is_empty() && inner.w > 8.0 && inner.h > 8.0 {
                for (gid, g) in layout_children(&kids[cid], &nodes, inner) {
                    if g.w >= 1.0 && g.h >= 1.0 {
                        rects.push((gid, g.x as f32, g.y as f32, g.w as f32, g.h as f32, 2u8));
                    }
                }
            }
        }
        layouts.push((id, rects));
    }
    let data = ViewData {
        root: root.name.clone(),
        total: root.size(apparent),
        mode: if apparent { "apparent size" } else { "disk usage" },
        generated: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
        w: VIEW_W,
        h: VIEW_H,
        nodes,
        layouts,
    };
    let json = serde_json::to_string(&data).unwrap_or_default().replace("</", "<\\/");
    let title = format!("dirsize — {} ({})", root.name, human(root.size(apparent)));
    TEMPLATE.replace("{{TITLE}}", &html_escape(&title)).replace("{{DATA}}", &json)
}

pub fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

const TEMPLATE: &str = r##"<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{{TITLE}}</title>
<style>
:root{--bg:#f6f7f9;--fg:#1d232b;--mut:#66707c;--card:#fff;--line:#d9dde3}
@media(prefers-color-scheme:dark){:root{--bg:#15181d;--fg:#e6e9ee;--mut:#9aa3ae;--card:#1e232a;--line:#323a44}}
*{box-sizing:border-box}body{margin:0;font:14px/1.4 system-ui,-apple-system,Segoe UI,sans-serif;background:var(--bg);color:var(--fg)}
header{padding:14px 20px 6px}h1{font-size:18px;margin:0 0 4px}.sub{color:var(--mut);font-size:12px}
#crumbs{padding:6px 20px;font-size:13px}#crumbs a{color:#2f6fd6;cursor:pointer;text-decoration:none}#crumbs a:hover{text-decoration:underline}
#crumbs span.sep{color:var(--mut);margin:0 4px}
main{display:flex;gap:14px;padding:6px 20px 20px;align-items:flex-start}
#mapwrap{flex:1;min-width:0;background:var(--card);border:1px solid var(--line);border-radius:8px;padding:6px}
svg{width:100%;height:auto;display:block}
svg rect{stroke:var(--card);stroke-width:1}svg g.n{cursor:pointer}svg g.n:hover rect{filter:brightness(1.12)}
svg text{font-size:11px;fill:#10161d;pointer-events:none}
aside{width:300px;background:var(--card);border:1px solid var(--line);border-radius:8px;padding:10px;max-height:760px;overflow:auto}
aside h2{font-size:13px;margin:0 0 8px}.row{display:flex;justify-content:space-between;gap:8px;padding:3px 4px;border-radius:4px;cursor:pointer}
.row:hover{background:var(--bg)}.row .nm{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.row .sz{color:var(--mut);white-space:nowrap}
.pb{height:3px;background:#2f6fd6;border-radius:2px;margin:0 4px 4px}
#tip{position:fixed;pointer-events:none;background:#10161d;color:#fff;padding:6px 9px;border-radius:6px;font-size:12px;display:none;max-width:420px;z-index:9}
.hint{color:var(--mut);font-size:12px;margin-top:8px}
@media(max-width:900px){main{flex-direction:column}aside{width:100%}}
</style></head><body>
<header><h1 id="title"></h1><div class="sub" id="sub"></div></header>
<div id="crumbs"></div>
<main><div id="mapwrap"><svg id="map" xmlns="http://www.w3.org/2000/svg"></svg></div>
<aside><h2 id="lh">Contents</h2><div id="list"></div><div class="hint">Click a folder to zoom in. Click the breadcrumb or press Backspace to go up.</div></aside></main>
<div id="tip"></div>
<script type="application/json" id="data">{{DATA}}</script>
<script>
(function(){
var D=JSON.parse(document.getElementById('data').textContent);
var N=D.nodes,L={};D.layouts.forEach(function(e){L[e[0]]=e[1];});
var svg=document.getElementById('map'),tip=document.getElementById('tip');
svg.setAttribute('viewBox','0 0 '+D.w+' '+D.h);
var cur=0;
function hs(b){var u=['B','KiB','MiB','GiB','TiB','PiB'],i=0;while(b>=1024&&i<u.length-1){b/=1024;i++;}return i?b.toFixed(1)+' '+u[i]:b+' B';}
function path(id){var p=[];while(id>=0){p.unshift(id);id=N[id][2];}return p;}
function full(id){return path(id).map(function(i){return N[i][0];}).join('/').replace(/\/+/g,'/');}
var hues={};
function color(id,lvl){var n=N[id];if(!n[3]&&n[0].charAt(0)=='(')return 'hsl(0,0%,'+(lvl==1?72:80)+'%)';var h=hues2(id);return 'hsl('+h+','+(n[3]?55:45)+'%,'+(lvl==1?(n[3]?62:72):(n[3]?74:82))+'%)';}
function hues2(id){var p=path(id),base=path(cur).length;var top=p[Math.min(base,p.length-1)];if(!(top in hues)){hues[top]=(Object.keys(hues).length*67+200)%360;}return hues[top];}
function el(t,a){var e=document.createElementNS('http://www.w3.org/2000/svg',t);for(var k in a)e.setAttribute(k,a[k]);return e;}
function draw(id){
  cur=id;hues={};while(svg.firstChild)svg.removeChild(svg.firstChild);
  var rects=L[id]||[];
  rects.forEach(function(r){
    var nid=r[0],n=N[nid],g=el('g',{'class':'n'});
    g.appendChild(el('rect',{x:r[1],y:r[2],width:Math.max(r[3],0),height:Math.max(r[4],0),fill:color(nid,r[5]),rx:r[5]==1?2:1}));
    if(r[3]>46&&r[4]>13){var hdr=r[5]==1&&L[nid];var t=el('text',{x:r[1]+4,y:r[2]+11});
      t.textContent=fit(hdr?n[0]+'  '+hs(n[1]):n[0],r[3]-8);g.appendChild(t);
      if(!hdr&&r[4]>28){var t2=el('text',{x:r[1]+4,y:r[2]+24,opacity:.7});t2.textContent=fit(hs(n[1]),r[3]-8);g.appendChild(t2);}}
    g.addEventListener('mousemove',function(ev){show(ev,nid);});
    g.addEventListener('mouseleave',function(){tip.style.display='none';});
    g.addEventListener('click',function(ev){ev.stopPropagation();var t=nid;if(r[5]==2&&!L[nid])t=N[nid][2];if(L[t]&&t!==cur)draw(t);});
    svg.appendChild(g);
  });
  crumbs();list();
}
function fit(s,w){var m=Math.floor(w/6.2);return s.length>m?(m>2?s.slice(0,m-1)+'…':''):s;}
function show(ev,id){var n=N[id],c=N[cur][1]||1,t=N[0][1]||1;
  tip.innerHTML='';var b=document.createElement('b');b.textContent=full(id);tip.appendChild(b);
  tip.appendChild(document.createElement('br'));
  tip.appendChild(document.createTextNode(hs(n[1])+' · '+(100*n[1]/c).toFixed(1)+'% of view · '+(100*n[1]/t).toFixed(1)+'% of total'+(n[3]?' · '+n[4]+' files':'')));
  tip.style.display='block';var x=ev.clientX+14,y=ev.clientY+14;if(x+tip.offsetWidth>innerWidth)x=ev.clientX-tip.offsetWidth-10;if(y+tip.offsetHeight>innerHeight)y=ev.clientY-tip.offsetHeight-10;tip.style.left=x+'px';tip.style.top=y+'px';}
function crumbs(){var c=document.getElementById('crumbs');c.innerHTML='';path(cur).forEach(function(id,i,a){
  if(i){var s=document.createElement('span');s.className='sep';s.textContent='›';c.appendChild(s);}
  var x=document.createElement(i==a.length-1?'b':'a');x.textContent=N[id][0]||'/';if(i<a.length-1)x.onclick=function(){draw(id);};c.appendChild(x);});
  var sz=document.createElement('span');sz.className='sub';sz.textContent='  ('+hs(N[cur][1])+')';c.appendChild(sz);}
function list(){var l=document.getElementById('list');l.innerHTML='';var tot=N[cur][1]||1;
  (L[cur]||[]).filter(function(r){return r[5]==1;}).forEach(function(r){var n=N[r[0]];
    var row=document.createElement('div');row.className='row';var a=document.createElement('span');a.className='nm';a.textContent=(n[3]?'📁 ':'')+n[0];
    var b=document.createElement('span');b.className='sz';b.textContent=hs(n[1]);row.appendChild(a);row.appendChild(b);
    row.onclick=function(){if(L[r[0]])draw(r[0]);};l.appendChild(row);var p=document.createElement('div');p.className='pb';p.style.width=(100*n[1]/tot).toFixed(1)+'%';l.appendChild(p);});}
document.addEventListener('keydown',function(e){if(e.key=='Backspace'||e.key=='Escape'){var p=N[cur][2];if(p>=0){e.preventDefault();draw(p);}}});
document.getElementById('title').textContent=D.root;
document.getElementById('sub').textContent=hs(D.total)+' ('+D.mode+') · '+N[0][4]+' files · generated '+D.generated+' by dirsize';
draw(0);
})();
</script></body></html>
"##;
