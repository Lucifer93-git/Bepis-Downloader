#![cfg_attr(target_os="windows",windows_subsystem="windows")]
mod model;mod browser;mod engine;mod updater;mod cli;
use eframe::egui;
use model::*;
use engine::{Event,Progress};
use std::{path::PathBuf,sync::mpsc::{self,Receiver},time::Duration};
enum UpdateEvent{Checked(anyhow::Result<Option<updater::Update>>),Progress(u64,u64),Prepared(anyhow::Result<PathBuf>)}
struct App{
 settings:Settings, screen:usize, game:usize, mode:usize, ids:String,url:String,name:String,tags:String,author:String,gender:String,personality:String,pages:String,hidden:bool,types:[bool;3],
 base:String,folder:String,progress:Progress,logs:String,details:bool,receiver:Option<Receiver<Event>>,destination:Option<PathBuf>,message:String,banner:Option<egui::TextureHandle>,logo:Option<egui::TextureHandle>,update_rx:Option<Receiver<UpdateEvent>>,available_update:Option<updater::Update>,
}
fn texture(ctx:&egui::Context,name:&str,bytes:&[u8])->Option<egui::TextureHandle>{let img=image::load_from_memory(bytes).ok()?.to_rgba8();let size=[img.width() as usize,img.height() as usize];Some(ctx.load_texture(name,egui::ColorImage::from_rgba_unmultiplied(size,img.as_raw()),Default::default()))}
fn browse(s:&mut String){if let Some(p)=rfd::FileDialog::new().pick_folder(){*s=p.display().to_string();}}
fn edit_menu(response:egui::Response,value:&mut String){
 response.context_menu(|ui|{
 if ui.button("Copy field").clicked(){ui.ctx().copy_text(value.clone());ui.close_menu();}
 if ui.button("Cut field").clicked(){ui.ctx().copy_text(std::mem::take(value));ui.close_menu();}
 if ui.button("Paste").clicked(){if let Ok(mut c)=arboard::Clipboard::new(){if let Ok(s)=c.get_text(){value.push_str(&s);}}ui.close_menu();}
 if ui.button("Clear field").clicked(){value.clear();ui.close_menu();}
 });
}
fn field(ui:&mut egui::Ui,label:&str,value:&mut String){ui.horizontal(|ui|{ui.label(label);let r=ui.add_sized([ui.available_width().max(100.),26.],egui::TextEdit::singleline(value));edit_menu(r,value);});}
fn folder_field(ui:&mut egui::Ui,label:&str,value:&mut String){ui.horizontal(|ui|{ui.label(label);let r=ui.add_sized([(ui.available_width()-85.).max(100.),26.],egui::TextEdit::singleline(value));edit_menu(r,value);if ui.button("Browse").clicked(){browse(value);}});}
fn open_path(p:&std::path::Path){#[cfg(target_os="windows")]let _=std::process::Command::new("explorer.exe").arg(p).spawn();#[cfg(not(target_os="windows"))]let _=std::process::Command::new("xdg-open").arg(p).spawn();}
impl App{
 fn new(cc:&eframe::CreationContext<'_>)->Self{
 cc.egui_ctx.set_visuals(egui::Visuals::dark());
 let settings=Settings::load();let base=Self::default_folder(&settings,0);
 Self{settings,screen:0,game:0,mode:0,ids:String::new(),url:String::new(),name:String::new(),tags:String::new(),author:String::new(),gender:String::new(),personality:String::new(),pages:"1".into(),hidden:false,types:[true;3],base,folder:String::new(),progress:Progress{phase:"Ready".into(),..Default::default()},logs:String::new(),details:false,receiver:None,destination:None,message:String::new(),banner:texture(&cc.egui_ctx,"banner",include_bytes!("../assets/banner.jpg")),logo:texture(&cc.egui_ctx,"logo",include_bytes!("../assets/app-icon.png")),update_rx:None,available_update:None}
 }
 fn default_folder(s:&Settings,g:usize)->String{let p=match g{0=>&s.kk_default_folder,1=>&s.ai_hs2_default_folder,_=>&s.default_save_location};if !p.is_empty(){p.clone()}else if !s.default_save_location.is_empty(){s.default_save_location.clone()}else{PathBuf::from(std::env::var_os("USERPROFILE").or_else(||std::env::var_os("HOME")).unwrap_or_default()).join("Downloads").display().to_string()}}
 fn select(&mut self,screen:usize){self.screen=screen;if screen<3{self.game=screen.min(2);self.base=Self::default_folder(&self.settings,self.game);self.url.clear();}}
 fn start(&mut self)->anyhow::Result<()>{
 if self.receiver.is_some(){anyhow::bail!("A download is already running");}
 if self.base.trim().is_empty(){anyhow::bail!("Choose a save location");}
 let route=if self.game==0{"koikatsu"}else{"aishoujo"};
 let source=if self.game<2&&self.mode<2{let r=if self.mode==0{route}else if self.game==0{"kkscenes"}else{"aiscenes"};Source::Ids(model::ids(&self.ids,r)?)}else{
 let user=self.game==2;let (start,end)=model::pages(&self.pages)?;
 if user&&!self.types.iter().any(|x|*x){anyhow::bail!("Select at least one download type");}
 let u=if self.url.trim().is_empty()&&!user{
 let mut u=url::Url::parse(&format!("{BASE}/{route}"))?;
 let mut seen=std::collections::HashSet::new();
 let tags=self.tags.split(',').map(str::trim).filter(|s|!s.is_empty()&&seen.insert(s.to_lowercase())).collect::<Vec<_>>().join(",");
 let gender=match self.gender.trim().to_lowercase().as_str(){""=>"","m"|"male"=>"Male","f"|"female"=>"Female",_=>anyhow::bail!("Gender must be Male, Female or blank")};
 for (k,v) in [("name",self.name.trim()),("tags",tags.as_str()),("gender",gender),("personality",self.personality.trim()),("author",if self.game==0{self.author.trim()}else{""})]{if !v.is_empty(){query(&mut u,k,Some(v));}}
 u
 }else{let u=validate_url(&self.url,route,user)?;self.settings.remember(user,u.as_str());self.settings.save()?;u};
 Source::Listing{url:u,user,hidden:self.hidden,start,end,types:if user{self.types}else{[true;3]}}
 };
 let mut dest=PathBuf::from(self.base.trim());
 let folder=self.folder.trim();
 if !folder.is_empty(){let p=std::path::Path::new(folder);if p.components().count()!=1||!matches!(p.components().next(),Some(std::path::Component::Normal(_))){anyhow::bail!("Folder name must be one folder, not a path");}
 if let Some(existing)=std::fs::read_dir(&dest).into_iter().flatten().filter_map(|e|e.ok()).find(|e|e.path().is_dir()&&e.file_name().to_string_lossy().eq_ignore_ascii_case(folder)){dest=existing.path();}else{dest.push(folder);}}
 let (tx,rx)=mpsc::channel();self.logs.clear();self.message.clear();self.progress=Progress{phase:"Preparing".into(),..Default::default()};self.destination=Some(dest.clone());self.receiver=Some(rx);
 engine::spawn(Job{source,destination:dest,settings:self.settings.clone()},tx);Ok(())
 }
 fn header(&self,ui:&mut egui::Ui){
 let (rect,_)=ui.allocate_exact_size(egui::vec2(ui.available_width(),126.),egui::Sense::hover());let p=ui.painter();p.rect_filled(rect,0.,egui::Color32::from_rgb(10,21,40));
 if let Some(tex)=&self.banner{let ratio=rect.width()/rect.height();let img=tex.aspect_ratio();let (u,v)=if ratio>img{(1.,img/ratio)}else{(ratio/img,1.)};let uv=egui::Rect::from_center_size(egui::pos2(0.5,0.5),egui::vec2(u,v));p.image(tex.id(),rect,uv,egui::Color32::WHITE);}
 let fade=(rect.width()*0.55).max(550.).min(rect.width());let mut mesh=egui::Mesh::default();let left=egui::Color32::from_rgba_unmultiplied(10,21,40,248);let right=egui::Color32::TRANSPARENT;
 mesh.colored_vertex(rect.left_top(),left);mesh.colored_vertex(egui::pos2(rect.left()+fade,rect.top()),right);mesh.colored_vertex(egui::pos2(rect.left()+fade,rect.bottom()),right);mesh.colored_vertex(rect.left_bottom(),left);mesh.add_triangle(0,1,2);mesh.add_triangle(0,2,3);p.add(egui::Shape::mesh(mesh));
 if let Some(tex)=&self.logo{let r=egui::Rect::from_min_size(rect.left_top()+egui::vec2(22.,30.),egui::vec2(64.,64.));p.image(tex.id(),r,egui::Rect::from_min_max(egui::Pos2::ZERO,egui::pos2(1.,1.)),egui::Color32::WHITE);}
 p.text(rect.left_top()+egui::vec2(106.,28.),egui::Align2::LEFT_TOP,"BepisDB Downloader",egui::FontId::proportional(32.),egui::Color32::WHITE);
 p.text(rect.left_top()+egui::vec2(106.,76.),egui::Align2::LEFT_TOP,format!("{} • Updated by LuC!f3r",env!("CARGO_PKG_VERSION")),egui::FontId::proportional(16.),egui::Color32::from_rgb(157,184,255));
 }
 fn check_updates(&mut self){if self.update_rx.is_some()||self.receiver.is_some(){return;}let (tx,rx)=mpsc::channel();self.update_rx=Some(rx);std::thread::spawn(move||{let _=tx.send(UpdateEvent::Checked(updater::check()));});}
 fn install_update(&mut self){if self.update_rx.is_some()||self.receiver.is_some(){return;}let Some(update)=self.available_update.clone()else{return;};let (tx,rx)=mpsc::channel();self.update_rx=Some(rx);std::thread::spawn(move||{let result=updater::prepare(&update,|n,total|{let _=tx.send(UpdateEvent::Progress(n,total));});let _=tx.send(UpdateEvent::Prepared(result));});}

}
impl eframe::App for App{
 fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){
 let mut finished=false;
 if let Some(rx)=&self.receiver{while let Ok(event)=rx.try_recv(){match event{Event::Log(s)=>{self.logs.push_str(&s);self.logs.push('\n');},Event::Progress(p)=>self.progress=p,Event::Finished(r)=>{finished=true;match r{Ok(p)=>self.progress=p,Err(e)=>{self.message=e.clone();self.logs.push_str(&e);self.progress.phase="Interrupted".into();}}}}}}
 if finished{self.receiver=None;}
 let mut update_done=false;
 if let Some(rx)=&self.update_rx{while let Ok(event)=rx.try_recv(){match event{
 UpdateEvent::Checked(r)=>{update_done=true;match r{Ok(Some(v))=>{self.message=format!("Update available: {}",v.version);self.available_update=Some(v);},Ok(None)=>{self.available_update=None;self.message="No newer Rust release available".into();},Err(e)=>self.message=format!("Update check failed: {e:#}")}},
 UpdateEvent::Progress(n,total)=>self.message=format!("Downloading update: {} / {} bytes",n,total),
 UpdateEvent::Prepared(r)=>{update_done=true;match r.and_then(|p|updater::launch(&p)){Ok(())=>ctx.send_viewport_cmd(egui::ViewportCommand::Close),Err(e)=>self.message=format!("Update failed: {e:#}")}}
 }}}
 if update_done{self.update_rx=None;}
 if self.receiver.is_some()||self.update_rx.is_some(){ctx.request_repaint_after(Duration::from_millis(100));}
 egui::TopBottomPanel::top("header").show(ctx,|ui|self.header(ui));
 egui::SidePanel::left("navigation").resizable(false).default_width(180.).show(ctx,|ui|{ui.heading("Downloader");for (i,n) in ["Koikatsu","AI / HS2","User Page","Settings","About / Updates"].iter().enumerate(){if ui.selectable_label(self.screen==i,*n).clicked(){self.select(i);}}ui.separator();ui.label(if self.receiver.is_some(){"Working"}else{"Ready"});});
 egui::CentralPanel::default().show(ctx,|ui|{egui::ScrollArea::vertical().show(ui,|ui|{
 if self.screen==3{
 ui.heading("Settings");
 egui::ComboBox::from_label("Browser").selected_text(&self.settings.browser).show_ui(ui,|ui|{for v in ["firefox","chrome","edge"]{ui.selectable_value(&mut self.settings.browser,v.into(),v);}});
 egui::ComboBox::from_label("Browser mode").selected_text(&self.settings.browser_mode).show_ui(ui,|ui|{for v in ["visible","headless"]{ui.selectable_value(&mut self.settings.browser_mode,v.into(),v);}});
 ui.horizontal(|ui|{ui.label("Page load delay (seconds)");ui.add(egui::DragValue::new(&mut self.settings.website_load_interval).range(5..=300));});
 field(ui,"WebDriver executable (optional)",&mut self.settings.driver_path);
 ui.label("Automatic driver setup uses bundled Selenium Manager. Optional driver path overrides it.");
 if ui.button("Browse driver").clicked(){if let Some(p)=rfd::FileDialog::new().pick_file(){self.settings.driver_path=p.display().to_string();}}
 folder_field(ui,"Default save location",&mut self.settings.default_save_location);folder_field(ui,"Koikatsu default folder",&mut self.settings.kk_default_folder);folder_field(ui,"AI / HS2 default folder",&mut self.settings.ai_hs2_default_folder);
 ui.checkbox(&mut self.settings.notify_on_complete,"Windows notification when download finishes");ui.checkbox(&mut self.settings.close_browser_after_download,"Close browser after download");if ui.button("Save Settings").clicked(){self.message=match self.settings.save(){Ok(())=>"Settings saved".into(),Err(e)=>e.to_string()};}
 }else if self.screen==4{
 ui.heading("About");ui.label(format!("Rust development build {}",env!("CARGO_PKG_VERSION")));ui.label("Original project: BepisDB-downloader by 0AwsD0");ui.hyperlink("https://github.com/0AwsD0/BepisDB-downloader");ui.label("Updated by LuC!f3r");ui.hyperlink("https://github.com/Lucifer93-git/Bepis-Downloader/releases");if ui.button("Check Rust releases").clicked(){self.check_updates();}
 if let Some(v)=&self.available_update{ui.label(format!("New version: {}",v.version));if ui.add_enabled(cfg!(windows)&&self.receiver.is_none()&&self.update_rx.is_none(),egui::Button::new("Update now")).clicked(){self.install_update();}}
 }else{
 ui.heading(["Koikatsu","AI Shoujo / Honey Select 2","User Page"][self.game]);
 ui.add_enabled_ui(self.receiver.is_none()&&self.update_rx.is_none(),|ui|{
 if self.game<2{ui.horizontal(|ui|{for (i,n) in ["Card IDs","Scene IDs","URL / Search"].iter().enumerate(){ui.selectable_value(&mut self.mode,i,*n);}});}
 if self.game<2&&self.mode<2{field(ui,"IDs (123, 125-130)",&mut self.ids);}else{
 field(ui,if self.game==2{"User Page URL"}else{"BepisDB URL (optional)"},&mut self.url);
 let recent=if self.game==2{&self.settings.recent_user_urls}else{&self.settings.recent_search_urls};egui::ComboBox::from_label("Recent URLs").selected_text("Select recent").show_ui(ui,|ui|{for s in recent{if ui.button(s).clicked(){self.url=s.clone();}}});
 if self.game<2{field(ui,"Name",&mut self.name);field(ui,"Tags",&mut self.tags);if self.game==0{field(ui,"Card Author",&mut self.author);}field(ui,"Gender",&mut self.gender);field(ui,"Personality",&mut self.personality);}else{ui.horizontal(|ui|{ui.checkbox(&mut self.types[0],"Characters");ui.checkbox(&mut self.types[1],"Clothing (KK)");ui.checkbox(&mut self.types[2],"Scenes");});}
 ui.checkbox(&mut self.hidden,"Show hidden cards");field(ui,"Pages (1 onward or 2-4)",&mut self.pages);
 }
 folder_field(ui,"Save location",&mut self.base);field(ui,"Folder name",&mut self.folder);
 if ui.button("Start Download").clicked(){if let Err(e)=self.start(){self.message=format!("{e:#}");}}
 });
 }
 ui.separator();ui.label(&self.progress.phase);let p=&self.progress;
 ui.label(format!("Page: {} / {} | Processed: {} / {} | Downloaded: {} | Skipped: {} | Failed: {}",p.page,p.pages,p.done,p.total,p.downloaded,p.skipped,p.failed.len()));
 let ratio=if p.total>0{p.done as f32/p.total as f32}else if p.phase=="Complete"{1.}else{0.};ui.add(egui::ProgressBar::new(ratio.clamp(0.,1.)).show_percentage());
 ui.horizontal(|ui|{
 if ui.add_enabled(self.destination.as_ref().is_some_and(|p|p.is_dir()),egui::Button::new("Open Download Folder")).clicked(){if let Some(p)=&self.destination{open_path(p);}}
 if ui.add_enabled(!self.progress.failed.is_empty(),egui::Button::new("Copy Failed IDs")).clicked(){match arboard::Clipboard::new().and_then(|mut c|c.set_text(self.progress.failed.join(", "))){Ok(())=>self.message="Copied failed IDs".into(),Err(e)=>self.message=e.to_string()}}
 if ui.add_enabled(!self.progress.failed.is_empty(),egui::Button::new("Export Failed IDs")).clicked(){if let Some(p)=rfd::FileDialog::new().set_file_name("bepis-failed-ids.txt").save_file(){self.message=match std::fs::write(p,self.progress.failed.join("\n")){Ok(())=>"Exported failed IDs".into(),Err(e)=>e.to_string()};}}
 });
 if ui.button(if self.details{"Hide Details"}else{"Show Details"}).clicked(){self.details=!self.details;}
 if self.details{egui::ScrollArea::vertical().id_salt("raw").max_height(220.).stick_to_bottom(true).show(ui,|ui|{ui.add(egui::TextEdit::multiline(&mut self.logs.as_str()).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY).interactive(false));});}
 if !self.message.is_empty(){ui.separator();ui.label(&self.message);}
 });});
 }
}
fn main()->eframe::Result<()> {if std::env::args_os().len()>1{if let Err(e)=cli::run(){eprintln!("{e:#}");std::process::exit(1);}return Ok(());}let icon=eframe::icon_data::from_png_bytes(include_bytes!("../assets/app-icon.png")).ok();let options=eframe::NativeOptions{viewport:{let v=egui::ViewportBuilder::default();if let Some(icon)=icon{v.with_icon(icon)}else{v}}.with_inner_size([1180.,850.]).with_min_inner_size([800.,600.]),..Default::default()};eframe::run_native("BepisDB Downloader — Rust",options,Box::new(|cc|Ok(Box::new(App::new(cc)))))}
