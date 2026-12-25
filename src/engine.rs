use crate::{browser::Browser,model::*};
use anyhow::{anyhow,bail,Result};
use serde_json::Value;
use std::{collections::{HashSet,HashMap},path::{Path,PathBuf},sync::mpsc::Sender,time::{Duration,Instant,SystemTime},thread};
#[derive(Clone,Default)]
pub struct Progress{pub phase:String,pub page:u32,pub pages:u32,pub total:usize,pub done:usize,pub downloaded:usize,pub skipped:usize,pub failed:Vec<String>}
pub enum Event{Log(String),Progress(Progress),Finished(Result<Progress,String>)}
fn log(tx:&Sender<Event>,s:impl Into<String>){let _=tx.send(Event::Log(s.into()));}
fn emit(tx:&Sender<Event>,p:&Progress){let _=tx.send(Event::Progress(p.clone()));}
const ROWS:&str=r#"return Array.from(document.querySelectorAll("a[href*='/view/']")).map(a=>{let m=a.href.match(/\/(koikatsu|aishoujo|kkscenes|kkclothing|aiscenes)\/view\/(\d+)/i);if(!m)return null;let e=a;for(let i=0;e&&i<8;i++,e=e.parentElement){if(e.querySelector("a.btn,button,a[download],a[href*='/download/']"))break;}return {route:m[1].toLowerCase(),id:m[2],element:e||a.parentElement};}).filter(Boolean);"#;
fn rows(b:&Browser)->Result<Vec<(Item,Value)>>{let v=b.script(ROWS,vec![])?;let mut seen=HashSet::new();Ok(v.as_array().ok_or_else(||anyhow!("Invalid listing response"))?.iter().filter_map(|r|{let i=Item{route:r["route"].as_str()?.into(),id:r["id"].as_str()?.parse().ok()?};seen.insert(i.clone()).then(||(i,r["element"].clone()))}).collect())}
fn last_page(b:&Browser,page:u32,count:usize)->Result<u32>{let v=b.script(r#"let p=0;for(let e of document.querySelectorAll('a,button')){let m=(e.href||'').match(/[?&]page=(\d+)/);if(m)p=Math.max(p,+m[1]);let t=e.innerText.trim();if(/^\d+$/.test(t)&&e.closest('.pagination,.pager,[class*=pagination]'))p=Math.max(p,+t);}let m=document.body.innerText.match(/([\d,]+)\s+(?:cards?|scenes?|results?|items?)\s+found/i);if(m)p=Math.max(p,Math.ceil(+m[1].replace(/,/g,'')/24));return p;"#,vec![])?;let n=v.as_u64().unwrap_or(0).min(100000) as u32;Ok(n.max(page).max(if count>=24{page.saturating_add(1)}else{page}))}
fn png_index(path:&Path)->HashSet<String>{walkdir::WalkDir::new(path).into_iter().filter_entry(|e|!e.file_name().to_string_lossy().starts_with(".bepis-job-")).filter_map(|e|e.ok()).filter(|x|x.file_type().is_file()).filter_map(|x|x.file_name().to_str().map(str::to_lowercase)).filter(|n|n.ends_with(".png")).collect()}
type Snapshot=HashMap<PathBuf,(u64,SystemTime)>;
fn snapshot(dir:&Path)->Snapshot{std::fs::read_dir(dir).into_iter().flatten().filter_map(|e|{let e=e.ok()?;let m=std::fs::symlink_metadata(e.path()).ok()?;m.file_type().is_file().then(|| (e.path(),(m.len(),m.modified().unwrap_or(SystemTime::UNIX_EPOCH))))}).collect()}
// Validate the PNG image without discarding game-specific bytes after IEND.
fn valid_png(path:&Path)->bool{
 use std::io::{Read,Seek,SeekFrom};
 let Ok(mut f)=std::fs::File::open(path) else{return false;};
 let Ok(meta)=f.metadata() else{return false;};
 let size=meta.len();
 let mut sig=[0;8];
 if f.read_exact(&mut sig).is_err()||sig!=[137,80,78,71,13,10,26,10]{return false;}
 let mut first=true;let mut idat=false;
 loop{
  let mut header=[0;8];if f.read_exact(&mut header).is_err(){return false;}
  let len=u32::from_be_bytes([header[0],header[1],header[2],header[3]]) as u64;
  let kind=&header[4..8];
  let Ok(pos)=f.stream_position() else{return false;};
  if len>0x7fff_ffff||pos.checked_add(len+4).is_none_or(|end|end>size){return false;}
  if first&&(kind!=b"IHDR"||len!=13){return false;}
  if !first&&kind==b"IHDR"{return false;}
  first=false;
  if kind==b"IDAT"{idat=true;}
  if kind==b"IEND"{
   let mut crc=[0;4];
   if len!=0||!idat||f.read_exact(&mut crc).is_err()||crc!=[174,66,96,130]{return false;}
   // Decode only the PNG prefix, checking image data as well as chunk boundaries.
   if f.seek(SeekFrom::Start(0)).is_err(){return false;}
   let reader=std::io::BufReader::new(f);
   return image::ImageReader::with_format(reader,image::ImageFormat::Png).decode().is_ok();
  }
  if f.seek(SeekFrom::Current((len+4) as i64)).is_err(){return false;}
 }
}
fn temp(p:&Path)->bool{matches!(p.extension().and_then(|s|s.to_str()).unwrap_or("").to_ascii_lowercase().as_str(),"part"|"crdownload"|"tmp"|"download")}
fn download(b:&Browser,dir:&Path,element:Option<Value>,item:&Item)->Result<PathBuf>{
 let before=snapshot(dir);
 if let Some(e)=element.clone(){b.script("arguments[0].scrollIntoView({block:'center'});",vec![e.clone()])?;b.hover(e)?;}
 let control=b.script(r#"let root=arguments[0]||document;return Array.from(root.querySelectorAll('a,button,[download]')).find(e=>e.getClientRects().length&&!e.disabled&&(/download/i.test((e.innerText||'')+' '+(e.title||'')+' '+(e.getAttribute('aria-label')||''))||e.hasAttribute('download')||/\/download\//i.test(e.href||'')))||null;"#,vec![element.unwrap_or(Value::Null)])?;
 if control.is_null(){bail!("No visible Download control");}
 b.script("arguments[0].scrollIntoView({block:'center'});",vec![control.clone()])?;
 if b.click(&control).is_err(){b.script("arguments[0].click();",vec![control])?;}
 let start=Instant::now();let mut last=start;let mut prev=before.clone();
 let mut candidate:Option<(PathBuf,(u64,SystemTime),Instant)>=None;
 let expected=item.filename();
 loop{
  thread::sleep(Duration::from_millis(500));
  let now=snapshot(dir);
  let changed:Vec<_>=now.iter().filter(|(p,s)|before.get(*p)!=Some(*s)).collect();
  if now!=prev{last=Instant::now();}
  if now.keys().any(|p|temp(p)){candidate=None;}
  else if let Some((p,s))=changed.iter().copied().find(|(p,s)|s.0>8&&p.file_name().and_then(|n|n.to_str()).is_some_and(|n|n.eq_ignore_ascii_case(&expected))){
   match &candidate{
    Some((old_path,old_meta,since)) if old_path==p&&old_meta==s=>{
     if since.elapsed()>=Duration::from_secs(2)&&valid_png(p){return Ok(p.to_path_buf());}
    },
    _=>candidate=Some((p.to_path_buf(),*s,Instant::now())),
   }
  }else{candidate=None;}
  prev=now;
  if last.elapsed()>=Duration::from_secs(180)||start.elapsed()>=Duration::from_secs(900){break;}
 }
 // Do not remove unrelated or still-active browser files.
 bail!("Expected PNG did not finish; inspect any partial files in the destination")
}
pub fn run(job:Job,tx:&Sender<Event>)->Result<Progress>{
 std::fs::create_dir_all(&job.destination)?;let dest=job.destination.canonicalize()?;let dest=PathBuf::from(dest.to_string_lossy().trim_start_matches(r"\\?\"));
 let mut p=Progress{phase:"Preparing".into(),..Default::default()};emit(tx,&p);
 let mut existing=png_index(&dest);
 let staging= tempfile::Builder::new().prefix(".bepis-job-").tempdir_in(&dest)?;
 let b=Browser::start(&job.settings,staging.path())?;
 let delay=job.settings.website_load_interval.clamp(5,300);
 let mut plan:Vec<(u32,Item)>=vec![];
 match &job.source{
 Source::Ids(items)=>plan.extend(items.iter().cloned().map(|i|(0,i))),
 Source::Listing{url,user,hidden,start,end,types}=>{
 let mut page=*start;if page>10000u32.div_ceil(24){bail!("Page is outside the BepisDB search result window");}let mut seen=HashSet::new();let mut previous=vec![];let mut signatures=HashSet::new();loop{
 b.open(page_url(url.clone(),*user,*hidden,page).as_str(),delay)?;
 let r=rows(&b)?;let signature:Vec<_>=r.iter().map(|(i,_)|i.clone()).collect();if signature.is_empty()||signature==previous||!signatures.insert(signature.clone()){break;}previous=signature;
 let n=last_page(&b,page,r.len())?;let limit=end.map_or(n,|e|e.min(n));
 // BepisDB documents a 10,000-result search window; stop at that window.
 let limit=limit.min(10000u32.div_ceil(24));p.phase="Scanning".into();p.page=page;p.pages=limit;
 for (i,_) in r.into_iter().take((10000usize.saturating_sub((page as usize-1)*24)).min(24)){if types[i.category()]&&seen.insert(i.clone()){if plan.len()>=MAX_ITEMS{bail!("Too many cards in one job");}plan.push((page,i));}}
 p.total=plan.len();emit(tx,&p);log(tx,format!("Scanned page {page}: {} selected so far",plan.len()));
 if page>=limit||page>=100000{break;}page+=1;
 }}
 }
 p.total=plan.len();let mut missing=vec![];
 for (page,i) in plan{if existing.contains(&i.filename().to_lowercase()){p.skipped+=1;p.done+=1;log(tx,format!("{}: Already exists",i.id));}else{missing.push((page,i));}}
 p.phase="Downloading".into();emit(tx,&p);
 let mut active_page=0;let mut page_rows=vec![];let mut completed=vec![];
 for (index,(page,i)) in missing.iter().enumerate(){
 let result=(||->Result<PathBuf>{
 if existing.contains(&i.filename().to_lowercase()){bail!("Duplicate item in plan");}
 let element=match &job.source{
 Source::Ids(_)=>{b.open(&i.url(),delay)?;None},
 Source::Listing{url,user,hidden,..}=>{if active_page!=*page{b.open(page_url(url.clone(),*user,*hidden,*page).as_str(),delay)?;page_rows=rows(&b)?;active_page=*page;}Some(page_rows.iter().find(|(x,_)|x==i).ok_or_else(||anyhow!("Item no longer on listing"))?.1.clone())}
 };download(&b,staging.path(),element,i)
 })();
 p.page=*page;p.done+=1;
 let result=result.and_then(|source|{
 let target=dest.join(i.filename());
 // Copy with create_new: never replace a card already saved by the user.
 let mut input=std::fs::File::open(&source)?;
 let mut output=tempfile::NamedTempFile::new_in(&dest)?;
 let before=input.metadata()?;
 let copied=std::io::copy(&mut input,&mut output)?;
 let after=input.metadata()?;
 if copied!=before.len()||after.len()!=before.len()||after.modified()?!=before.modified()?{bail!("Downloaded file changed during copy");}
 output.as_file().sync_all()?;
 if !valid_png(output.path()){bail!("Saved PNG failed verification");}
 output.persist_noclobber(&target)?;
 let _=std::fs::remove_file(source);
 Ok(target)
 });
 match result{Ok(target)=>{p.downloaded+=1;completed.push((i.id.to_string(),target));existing.insert(i.filename().to_lowercase());log(tx,format!("{}: Downloaded",i.id));},Err(e)=>{p.failed.push(i.id.to_string());log(tx,format!("{}: Failed: {e:#}",i.id));}}
 emit(tx,&p);
 if index+1<missing.len(){let wait=if (index+1)%10==0{5}else{3};if wait==5{p.phase="Waiting 5 seconds".into();emit(tx,&p);log(tx,"Waiting 5 seconds to avoid overloading the website");}thread::sleep(Duration::from_secs(wait));p.phase="Downloading".into();}
 }
 for (id,path) in completed{if !valid_png(&path){p.downloaded=p.downloaded.saturating_sub(1);p.failed.push(id);log(tx,format!("Post-download verification failed: {}",path.display()));}}
 // Stop the browser if any partial files remain, so cleanup cannot race a download.
 let partial=snapshot(staging.path()).keys().any(|p|temp(p));
 if job.settings.browser_mode!="headless"&&!job.settings.close_browser_after_download&&!partial{
 // No active partial downloads remain. Preserve the user's visible browser.
 b.keep_open();
 }else{drop(b);}
 let mut cleanup_error=None;
 let mut stage=Some(staging);
 if let Some(dir)=stage.take(){
  let path=dir.keep();
  for attempt in 0..10{
   match std::fs::remove_dir_all(&path){
    Ok(())=>{cleanup_error=None;break;},
    Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{cleanup_error=None;break;},
    Err(e)=>{cleanup_error=Some(e);if attempt<9{thread::sleep(Duration::from_millis(500));}}
   }
  }
  if let Some(e)=cleanup_error{bail!("Downloads processed, but temporary workspace cleanup failed at {}: {e}",path.display());}
 }
 p.phase=if p.failed.is_empty(){"Complete"}else{"Finished with failures"}.into();emit(tx,&p);
 if job.settings.notify_on_complete{let _=notify_rust::Notification::new().summary("BepisDB Downloader").body(&format!("Downloaded: {} | Skipped: {} | Failed: {}",p.downloaded,p.skipped,p.failed.len())).show();}
 Ok(p)
}
pub fn spawn(job:Job,tx:Sender<Event>){thread::spawn(move||{let result=run(job,&tx).map_err(|e|format!("{e:#}"));let _=tx.send(Event::Finished(result));});}

#[cfg(test)]mod tests{use super::*;#[test]fn ignores_staging(){let d=tempfile::tempdir().unwrap();let stage=d.path().join(".bepis-job-test");std::fs::create_dir(&stage).unwrap();std::fs::write(stage.join("KK_000001.png"),b"x").unwrap();std::fs::write(d.path().join("KK_000002.PNG"),b"x").unwrap();let set=png_index(d.path());assert!(!set.contains("kk_000001.png"));assert!(set.contains("kk_000002.png"));}#[test]fn rejects_truncated_png(){let d=tempfile::tempdir().unwrap();let p=d.path().join("card.png");std::fs::write(&p,[137,80,78,71,13,10,26,10,0]).unwrap();assert!(!valid_png(&p));}}

#[cfg(test)]mod card_validation_tests{
 use super::*;
 #[test]fn accepts_card_payload_after_iend(){
  let d=tempfile::tempdir().unwrap();let p=d.path().join("card.png");
  image::RgbaImage::from_pixel(2,2,image::Rgba([12,34,56,255])).save(&p).unwrap();
  assert!(valid_png(&p));
  let mut data=std::fs::read(&p).unwrap();data.extend_from_slice(b"game-specific card payload");
  std::fs::write(&p,&data).unwrap();assert!(valid_png(&p));assert_eq!(std::fs::read(&p).unwrap(),data);
 }
 #[test]fn rejects_missing_iend(){
  let d=tempfile::tempdir().unwrap();let p=d.path().join("card.png");
  image::RgbaImage::new(2,2).save(&p).unwrap();
  let mut data=std::fs::read(&p).unwrap();data.truncate(data.len()-12);
  std::fs::write(&p,data).unwrap();assert!(!valid_png(&p));
 }
}
