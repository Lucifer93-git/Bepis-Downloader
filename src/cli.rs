use crate::{model::*,engine::{self,Event}};
use anyhow::{bail,Result};
use clap::Parser;
use std::{path::PathBuf,sync::mpsc};
#[derive(Parser)]
#[command(version,about="BepisDB Downloader V2 command line")]
struct Args{
 #[arg(long,default_value="koikatsu",value_parser=["koikatsu","aishoujo","kkscenes","aiscenes","kkclothing"])] route:String,
 #[arg(long,conflicts_with="url")] ids:Option<String>,
 #[arg(long)] url:Option<String>,
 #[arg(long)] user:bool,
 #[arg(long)] hidden:bool,
 #[arg(long,default_value="1")] pages:String,
 #[arg(long)] destination:PathBuf,
 #[arg(long,value_parser=["firefox","chrome","edge"])] browser:Option<String>,
 #[arg(long)] headless:bool,
 #[arg(long)] close_browser:bool,
 #[arg(long)] driver:Option<String>,
 #[arg(long,default_value="characters,clothing,scenes")] types:String,
}
pub fn run()->Result<()>{
 let a=Args::parse();let mut settings=Settings::load();
 if let Some(browser)=a.browser{settings.browser=browser;}
 if a.headless{settings.browser_mode="headless".into();}
 if a.close_browser{settings.close_browser_after_download=true;}
 if let Some(p)=a.driver{settings.driver_path=p;}
 let source=if let Some(raw)=a.ids{Source::Ids(ids(&raw,&a.route)?)}else{
 let (start,end)=pages(&a.pages)?;
 let url=validate_url(&a.url.ok_or_else(||anyhow::anyhow!("Provide --ids or --url"))?,&a.route,a.user)?;
 let types=["characters","clothing","scenes"].map(|t|a.types.split(',').any(|s|s.trim()==t));
 if !types.iter().any(|v|*v){bail!("Select at least one type");}
 Source::Listing{url,user:a.user,hidden:a.hidden,start,end,types}
 };
 let (tx,rx)=mpsc::channel();engine::spawn(Job{source,destination:a.destination,settings},tx);
 for event in rx{match event{Event::Log(s)=>println!("{s}"),Event::Progress(p)=>println!("{}: {}/{} | downloaded {} skipped {} failed {}",p.phase,p.done,p.total,p.downloaded,p.skipped,p.failed.len()),Event::Finished(r)=>{let p=r.map_err(anyhow::Error::msg)?;if !p.failed.is_empty(){bail!("Failed IDs: {}",p.failed.join(", "));}return Ok(());}}}
 bail!("Download worker disconnected")
}
