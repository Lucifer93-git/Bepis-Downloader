use anyhow::{anyhow,bail,Context,Result};
use reqwest::blocking::Client;
use serde_json::{json,Value};
use std::{path::Path,process::{Child,Command,Stdio},time::Duration,thread};
use crate::model::Settings;
// Keep driver console processes hidden without hiding the selected browser.
fn background_command(program:impl AsRef<std::ffi::OsStr>)->Command{
 let mut command=Command::new(program);
 command.current_dir(std::env::temp_dir());
 #[cfg(windows)]{use std::os::windows::process::CommandExt;command.creation_flags(0x08000000);}
 command
}
// Selenium Manager is a standalone native executable; no Python runtime is needed.
fn resolve_driver(browser:&str,exe:&str)->Result<std::path::PathBuf>{
 let bundled=std::env::current_exe()?.parent().ok_or_else(||anyhow!("Missing app directory"))?.join(if cfg!(windows){"selenium-manager.exe"}else{"selenium-manager"});
 let internal=bundled.parent().unwrap_or(Path::new(".")).join("_internal").join(bundled.file_name().unwrap());
 let manager=if internal.is_file(){internal}else if bundled.is_file(){bundled}else{std::path::PathBuf::from(if cfg!(windows){"selenium-manager.exe"}else{"selenium-manager"})};
 let result=background_command(manager).args(["--browser",browser,"--output","json","--avoid-browser-download"]).output();
 if let Ok(output)=result{
  if output.status.success(){if let Ok(v)=serde_json::from_slice::<Value>(&output.stdout){
   if let Some(p)=v["result"]["driver_path"].as_str(){let p=std::path::PathBuf::from(p);if p.is_file(){return Ok(p);}}
  }}
 }
 // Preserve manual PATH setup as a fallback.
 Ok(std::path::PathBuf::from(exe))
}
fn diagnostics(log:&std::fs::File)->String{
 use std::io::{Read,Seek,SeekFrom};
 let result=(||->std::io::Result<String>{let mut f=log.try_clone()?;let len=f.metadata()?.len();f.seek(SeekFrom::Start(len.saturating_sub(8192)))?;let mut bytes=Vec::new();f.take(8192).read_to_end(&mut bytes)?;Ok(String::from_utf8_lossy(&bytes).trim().to_owned())})();
 match result{Ok(s) if !s.is_empty()=>s,_=>"No driver output captured".into()}
}
pub struct Browser{client:Client,base:String,session:String,child:Option<Child>}
impl Browser{
 pub fn start(s:&Settings,dest:&Path)->Result<Self>{
  let exe=match s.browser.as_str(){"firefox"=>"geckodriver","chrome"=>"chromedriver","edge"=>"msedgedriver",_=>bail!("Unsupported browser")};
  let configured=if s.driver_path.is_empty(){std::env::var_os("BEPIS_DRIVER").map(std::path::PathBuf::from)}else{Some(s.driver_path.clone().into())};
  let driver=match configured{Some(p)=>p.canonicalize().context("Resolve configured WebDriver path")?,None=>resolve_driver(&s.browser,exe)?};
  let port=std::net::TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
  let head=s.browser_mode=="headless";
  let log=tempfile::tempfile().context("Create WebDriver diagnostic log")?;
  let mut command=background_command(&driver);
  if s.browser=="firefox"{
   // Never forward automation startup to an existing personal Firefox instance.
   command.env("MOZ_NO_REMOTE","1").env_remove("MOZ_HEADLESS").env_remove("MOZ_HEADLESS_WIDTH").env_remove("MOZ_HEADLESS_HEIGHT");
   if head{command.env("MOZ_HEADLESS","1").env("MOZ_HEADLESS_WIDTH","1920").env("MOZ_HEADLESS_HEIGHT","1080");}
  }
  let client=Client::builder().timeout(Duration::from_secs(65)).no_proxy().build()?;
  let child=command.arg(format!("--port={port}")).stdout(Stdio::from(log.try_clone()?)).stderr(Stdio::from(log.try_clone()?)).spawn().with_context(||format!("Install a matching {exe} or select its path in Settings"))?;
  let mut b=Self{client,base:format!("http://127.0.0.1:{port}"),session:String::new(),child:Some(child)};
  let mut ready=false;for _ in 0..100{if let Some(status)=b.child.as_mut().unwrap().try_wait()?{bail!("WebDriver exited during startup: {status}; {}",diagnostics(&log));}if b.client.get(format!("{}/status",b.base)).timeout(Duration::from_millis(500)).send().is_ok(){ready=true;break;}thread::sleep(Duration::from_millis(200));}
  if !ready{bail!("WebDriver did not start: {}",diagnostics(&log));}
  let dir=dest.to_string_lossy();
  let caps=match s.browser.as_str(){
   "firefox"=>json!({"browserName":"firefox","moz:firefoxOptions":{"args":if head{vec!["-no-remote","-new-instance","-headless","--width=1920","--height=1080"]}else{vec!["-no-remote","-new-instance"]},"prefs":{"browser.download.folderList":2,"browser.download.dir":dir,"browser.download.useDownloadDir":true,"browser.helperApps.neverAsk.saveToDisk":"image/png;application/octet-stream","dom.webnotifications.enabled":false}}}),
   n=>{let key=if n=="edge"{"ms:edgeOptions"}else{"goog:chromeOptions"};let mut c=json!({"browserName":if n=="edge"{"MicrosoftEdge"}else{"chrome"}});c[key]=json!({"args":if head{vec!["--headless=new","--window-size=1920,1080","--disable-notifications"]}else{vec!["--disable-notifications"]},"prefs":{"download.default_directory":dir,"download.prompt_for_download":false,"download.directory_upgrade":true}});c}
  };
  let v=b.request("POST","/session",Some(json!({"capabilities":{"alwaysMatch":caps}}))).map_err(|e|anyhow!("{e:#}\nBrowser: {} ({})\nWebDriver diagnostics: {}",s.browser,s.browser_mode,diagnostics(&log)))?;
  b.session=v["sessionId"].as_str().ok_or_else(||anyhow!("Missing session ID"))?.into();
  b.cmd("POST","/timeouts",Some(json!({"pageLoad":45000,"script":30000})))?;Ok(b)
 }
 fn request(&self,method:&str,path:&str,body:Option<Value>)->Result<Value>{
  let mut r=self.client.request(method.parse()?,format!("{}{}",self.base,path));if let Some(body)=body{r=r.json(&body);}
  let r=r.send()?;let status=r.status();let v:Value=r.json()?;if !status.is_success()||v["value"]["error"].is_string(){bail!("WebDriver: {}",v["value"]["message"]);}Ok(v["value"].clone())
 }
 pub fn cmd(&self,m:&str,p:&str,body:Option<Value>)->Result<Value>{self.request(m,&format!("/session/{}{}",self.session,p),body)}
 fn trusted_page(raw:&str)->Result<()>{
 let u=url::Url::parse(raw)?;
 if u.scheme()!="https"||u.host_str()!=Some("db.bepis.moe")||u.port().is_some()||!u.username().is_empty()||u.password().is_some(){bail!("Unexpected browser destination");}Ok(())
 }
 pub fn open(&self,url:&str,delay:u64)->Result<()>{Self::trusted_page(url)?;self.cmd("POST","/url",Some(json!({"url":url})))?;thread::sleep(Duration::from_secs(delay.clamp(5,300)));let current=self.cmd("GET","/url",None)?;Self::trusted_page(current.as_str().ok_or_else(||anyhow!("Missing browser URL"))?)?;Ok(())}
 pub fn script(&self,script:&str,args:Vec<Value>)->Result<Value>{let current=self.cmd("GET","/url",None)?;Self::trusted_page(current.as_str().ok_or_else(||anyhow!("Missing browser URL"))?)?;self.cmd("POST","/execute/sync",Some(json!({"script":script,"args":args})))}
 pub fn hover(&self,element:Value)->Result<()>{self.cmd("POST","/actions",Some(json!({"actions":[{"type":"pointer","id":"mouse","parameters":{"pointerType":"mouse"},"actions":[{"type":"pointerMove","duration":250,"origin":element,"x":0,"y":0}]}]})))?;thread::sleep(Duration::from_millis(400));Ok(())}
 pub fn click(&self,element:&Value)->Result<()>{let id=element["element-6066-11e4-a52e-4f735466cecf"].as_str().ok_or_else(||anyhow!("Missing Download control"))?;self.cmd("POST",&format!("/element/{id}/click"),Some(json!({})))?;Ok(())}
 pub fn keep_open(mut self){if let Some(mut child)=self.child.take(){let _=thread::spawn(move||{let _=child.wait();});}self.session.clear();}
}
impl Drop for Browser{fn drop(&mut self){if !self.session.is_empty(){let _=self.cmd("DELETE","",None);}if let Some(mut child)=self.child.take(){let _=child.kill();let _=child.wait();}}}
