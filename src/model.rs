use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::PathBuf};
use url::Url;
pub const MAX_ITEMS:usize=100_001;
pub const BASE: &str = "https://db.bepis.moe";
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
 pub browser:String, pub browser_mode:String, pub website_load_interval:u64,
 pub close_browser_after_download:bool, pub notify_on_complete:bool,
 pub default_save_location:String, pub kk_default_folder:String, pub ai_hs2_default_folder:String,
 pub recent_search_urls:Vec<String>, pub recent_user_urls:Vec<String>, pub driver_path:String,
}
impl Default for Settings {
 fn default()->Self { Self{browser:"firefox".into(),browser_mode:"visible".into(),website_load_interval:5,
 close_browser_after_download:false,notify_on_complete:true,default_save_location:String::new(),
 kk_default_folder:String::new(),ai_hs2_default_folder:String::new(),recent_search_urls:vec![],recent_user_urls:vec![],driver_path:String::new()} }
}
pub fn config_dir()->PathBuf { std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(||PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")).join("BepisDB Downloader") }
impl Settings {
 pub fn load()->Self {
  let dir=config_dir();
  if let Ok(s)=std::fs::read_to_string(dir.join("rust-settings.json")) { if let Ok(v)=serde_json::from_str(&s){return v;} }
  let mut v=Self::default();
  let old=std::fs::read_to_string(dir.join("config.ini")).or_else(|_|std::fs::read_to_string("config.ini")).unwrap_or_default();
  for line in old.lines(){if let Some((k,x))=line.split_once('='){let x=x.trim();match k.trim(){
   "browser"=>v.browser=x.into(),"browser_mode"=>v.browser_mode=x.into(),
   "website_load_interval"=>v.website_load_interval=x.parse::<u64>().unwrap_or(5).max(5),
   "close_browser_after_download"=>v.close_browser_after_download=x=="1",
   "notify_on_complete"=>v.notify_on_complete=x=="1",
   "default_save_location"=>v.default_save_location=x.into(),"kk_default_folder"=>v.kk_default_folder=x.into(),
   "ai_hs2_default_folder"=>v.ai_hs2_default_folder=x.into(),
   "recent_search_urls"=>v.recent_search_urls=serde_json::from_str(x).unwrap_or_default(),
   "recent_user_urls"=>v.recent_user_urls=serde_json::from_str(x).unwrap_or_default(),_=>{} }}}
  v
 }
 pub fn save(&self)->Result<()> {let p=config_dir();std::fs::create_dir_all(&p)?;let mut f=tempfile::NamedTempFile::new_in(&p)?;use std::io::Write;f.write_all(&serde_json::to_vec_pretty(self)?)?;f.as_file().sync_all()?;f.persist(p.join("rust-settings.json"))?;Ok(())}
 pub fn remember(&mut self,user:bool,url:&str){let v=if user{&mut self.recent_user_urls}else{&mut self.recent_search_urls};v.retain(|x|x!=url);v.insert(0,url.into());v.truncate(10);}
}
#[derive(Clone,Debug,PartialEq,Eq,Hash)]
pub struct Item {pub route:String,pub id:u64}
impl Item {
 pub fn prefix(&self)->&str {match self.route.as_str(){"koikatsu"=>"KK","kkscenes"=>"KKSCENE","kkclothing"=>"KKCLOTHING","aishoujo"=>"AI","aiscenes"=>"AISCENE",_=>"UNKNOWN"}}
 pub fn filename(&self)->String{format!("{}_{:06}.png",self.prefix(),self.id)}
 pub fn url(&self)->String{format!("{}/{}/view/{}",BASE,self.route,self.id)}
 pub fn category(&self)->usize {match self.route.as_str(){"kkclothing"=>1,"kkscenes"|"aiscenes"=>2,_=>0}}
}
pub fn ids(raw:&str,route:&str)->Result<Vec<Item>>{
 let mut out=vec![];let mut seen=HashSet::new();
 for token in raw.split(',').map(str::trim).filter(|x|!x.is_empty()){
  let (a,b)=token.split_once('-').unwrap_or((token,token));
  let a:u64=a.trim().parse()?;let b:u64=b.trim().parse()?;
  if a.abs_diff(b)>100_000{bail!("ID range too large");}
  let mut n=a;loop{if seen.insert(n){if out.len()>=MAX_ITEMS{bail!("Too many IDs in one job");}out.push(Item{route:route.into(),id:n});}if n==b{break;}if a<b{n+=1}else{n-=1}}
 }if out.is_empty(){bail!("Enter at least one ID");}Ok(out)
}
pub fn pages(raw:&str)->Result<(u32,Option<u32>)>{let s=raw.trim();let (a,b)=match s.split_once('-'){Some((a,b))=>(a.trim().parse::<u32>()?,Some(b.trim().parse::<u32>()?)),None=>(s.parse::<u32>()?,None)};if a==0||a>100000||b.is_some_and(|b|b<a||b>100000){bail!("Invalid page range");}Ok((a,b))}
pub fn validate_url(raw:&str,route:&str,user:bool)->Result<Url>{
 let raw=raw.trim();let mut u=Url::parse(&if raw.contains("://"){raw.to_owned()}else{format!("https://{raw}")})?;
 if matches!(u.host_str(),Some("bepis.moe"|"www.db.bepis.moe")){u.set_host(Some("db.bepis.moe"))?;}
 if u.host_str()!=Some("db.bepis.moe")||!matches!(u.scheme(),"http"|"https")||!u.username().is_empty()||u.password().is_some()||u.port().is_some(){bail!("Use a BepisDB URL");}
 u.set_scheme("https").map_err(|_|anyhow::anyhow!("Invalid URL scheme"))?;
 u.set_fragment(None);
 let path=u.path().trim_end_matches('/');
 if user {if !path.strip_prefix("/user/").is_some_and(|v|!v.is_empty()&&v.bytes().all(|c|c.is_ascii_digit())){bail!("Expected /user/ID");}}
 else if path!=format!("/{route}"){bail!("URL does not match selected game");}Ok(u)
}
pub fn query(u:&mut Url,k:&str,v:Option<&str>){let pairs:Vec<_>=u.query_pairs().filter(|(x,_)|!x.eq_ignore_ascii_case(k)).map(|(x,y)|(x.into_owned(),y.into_owned())).collect();u.set_query(None);if !pairs.is_empty()||v.is_some(){let mut q=u.query_pairs_mut();q.extend_pairs(pairs);if let Some(v)=v{q.append_pair(k,v);}}}
pub fn page_url(mut u:Url,user:bool,hidden:bool,page:u32)->Url{
 if user{let id=u.path().trim_end_matches('/').rsplit('/').next().unwrap_or("").to_owned();query(&mut u,"uploaderId",Some(&id));query(&mut u,"includeHidden",Some(if hidden{"true"}else{"false"}));query(&mut u,"hidden",None);}
 else{query(&mut u,"hidden",hidden.then_some("true"));}
 let p=page.to_string();query(&mut u,"page",if page>1{Some(p.as_str())}else{None});u
}
#[derive(Clone)]
pub enum Source{Ids(Vec<Item>),Listing{url:Url,user:bool,hidden:bool,start:u32,end:Option<u32>,types:[bool;3]}}
#[derive(Clone)]
pub struct Job{pub source:Source,pub destination:PathBuf,pub settings:Settings}
#[cfg(test)]
mod tests{use super::*;#[test]fn ranges(){assert_eq!(ids("3-1,2,5","koikatsu").unwrap().iter().map(|x|x.id).collect::<Vec<_>>(),vec![3,2,1,5]);}#[test]fn names(){assert_eq!(ids("42","kkclothing").unwrap()[0].filename(),"KKCLOTHING_000042.png");}#[test]fn hidden(){let u=validate_url("db.bepis.moe/user/12?hidden=true","",true).unwrap();let u=page_url(u,true,true,2);assert!(u.as_str().contains("includeHidden=true"));assert!(!u.as_str().contains("hidden=true"));}#[test]fn invalid(){assert!(validate_url("https://db.bepis.moe.evil.test/koikatsu","koikatsu",false).is_err());assert!(pages("4-2").is_err());}}
