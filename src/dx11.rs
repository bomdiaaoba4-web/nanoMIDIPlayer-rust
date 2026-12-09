//! Native Direct3D 11 platform backend for the existing egui UI.
//! Hardware feature level 10.0+; explicit WARP fallback for machines without working graphics acceleration.
use super::{App, egui, startup_log, APP_CREATION_ENTERED, app_viewport};
use std::{sync::atomic::Ordering, time::{Duration, Instant}};
use windows::{core::Interface, Win32::{Foundation::{BOOL, HWND}, Graphics::{
    Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_10_0},
    Direct3D11::*, Dxgi::{Common::*, *}
}}};
use winit::{application::ApplicationHandler, event::WindowEvent, event_loop::{ActiveEventLoop, ControlFlow, EventLoop}, raw_window_handle::{HasWindowHandle, RawWindowHandle}, window::{Window, WindowId}};

type Result<T> = std::result::Result<T,String>;
fn err(e: impl std::fmt::Display)->String{e.to_string()}
const FRAME_FORMAT: DXGI_FORMAT=DXGI_FORMAT_R8G8B8A8_UNORM_SRGB;
const HARDWARE_FRAME_INTERVAL:Duration=Duration::from_millis(16);
const LEGACY_FRAME_INTERVAL:Duration=Duration::from_millis(33);
const SOFTWARE_FRAME_INTERVAL:Duration=Duration::from_millis(50);

struct Graphics {
    device:ID3D11Device,
    immediate:ID3D11DeviceContext,
    swap:IDXGISwapChain,
    target:Option<ID3D11RenderTargetView>,
    renderer:egui_directx11::Renderer,
    size:(u32,u32),
    legacy:bool,
    software:bool,
}
impl Graphics {
    fn new(window:&Window,software:bool)->Result<Self>{
        let raw=window.window_handle().map_err(err)?.as_raw();
        let RawWindowHandle::Win32(raw)=raw else{return Err("Expected Win32 window".into())};
        let hwnd=HWND(raw.hwnd.get() as _);
        let mut device=None;
        let mut immediate=None;
        let mut level=D3D_FEATURE_LEVEL(0);
        unsafe{
            D3D11CreateDevice(None::<&IDXGIAdapter>,if software{D3D_DRIVER_TYPE_WARP}else{D3D_DRIVER_TYPE_HARDWARE},None,
                D3D11_CREATE_DEVICE_FLAG(0),
                Some(&[D3D_FEATURE_LEVEL_11_0,D3D_FEATURE_LEVEL_10_1,D3D_FEATURE_LEVEL_10_0]),
                D3D11_SDK_VERSION,Some(&mut device),Some(&mut level),Some(&mut immediate))
        }.map_err(err)?;
        let device=device.ok_or("D3D11 device missing")?;
        let immediate=immediate.ok_or("D3D11 context missing")?;
        let dxgi:IDXGIDevice=device.cast().map_err(err)?;
        let adapter=unsafe{dxgi.GetAdapter()}.map_err(err)?;
        let desc=unsafe{adapter.GetDesc()}.map_err(err)?;
        if !software && desc.VendorId==0x1414 && desc.DeviceId==0x008c{return Err("Refusing Microsoft software adapter in D3D11 hardware path".into())}
        let name=String::from_utf16_lossy(&desc.Description).trim_end_matches('\0').to_owned();
        startup_log(&format!("Selected GPU: backend: Dx11, device_type: {}, name: {name:?}, vendor: 0x{:04X}, device: 0x{:04X}, feature_level: 0x{:04X}",if software{"Cpu (WARP)"}else{"Hardware"},desc.VendorId,desc.DeviceId,level.0));
        let factory:IDXGIFactory=unsafe{adapter.GetParent()}.map_err(err)?;
        let size=window.inner_size();
        let size=(size.width.max(1),size.height.max(1));
        let swap_desc=DXGI_SWAP_CHAIN_DESC{
            BufferDesc:DXGI_MODE_DESC{Width:size.0,Height:size.1,Format:FRAME_FORMAT,..Default::default()},
            SampleDesc:DXGI_SAMPLE_DESC{Count:1,Quality:0},
            BufferUsage:DXGI_USAGE_RENDER_TARGET_OUTPUT,BufferCount:2,OutputWindow:hwnd,
            Windowed:BOOL(1),SwapEffect:DXGI_SWAP_EFFECT_DISCARD,Flags:0,
        };
        let mut swap=None;
        unsafe{factory.CreateSwapChain(&device,&swap_desc,&mut swap).ok()}.map_err(err)?;
        let swap=swap.ok_or("DXGI swap chain missing")?;
        unsafe{factory.MakeWindowAssociation(hwnd,DXGI_MWA_NO_ALT_ENTER)}.map_err(err)?;
        let target=Some(Self::target(&device,&swap)?);
        let renderer=egui_directx11::Renderer::new(&device).map_err(err)?;
        Ok(Self{device,immediate,swap,target,renderer,size,legacy:level.0<D3D_FEATURE_LEVEL_11_0.0,software})
    }
    fn target(device:&ID3D11Device,swap:&IDXGISwapChain)->Result<ID3D11RenderTargetView>{
        let texture=unsafe{swap.GetBuffer::<ID3D11Texture2D>(0)}.map_err(err)?;
        let mut target=None;
        unsafe{device.CreateRenderTargetView(&texture,None,Some(&mut target))}.map_err(err)?;
        target.ok_or_else(||"D3D11 render target missing".into())
    }
    fn resize(&mut self,width:u32,height:u32)->Result<()>{
        if width==0 || height==0 || self.size==(width,height){return Ok(())}
        self.target.take();
        unsafe{
            self.immediate.ClearState();
            self.immediate.Flush();
            self.swap.ResizeBuffers(2,width,height,FRAME_FORMAT,DXGI_SWAP_CHAIN_FLAG(0))
        }.map_err(err)?;
        self.target=Some(Self::target(&self.device,&self.swap)?);
        self.size=(width,height);
        Ok(())
    }
    fn render(&mut self,ctx:&egui::Context,output:egui_directx11::RendererOutput,scale:f32)->Result<()>{
        let target=self.target.as_ref().ok_or("Missing render target")?;
        unsafe{self.immediate.ClearRenderTargetView(target,&[0.,0.,0.,1.])}
        self.renderer.render(&self.immediate,target,ctx,output,scale).map_err(err)?;
        unsafe{self.swap.Present(1,DXGI_PRESENT(0)).ok()}.map_err(err)?;
        Ok(())
    }
}

#[derive(Clone,Copy)]
struct Repaint{when:Instant,pass:u64}
struct Runner{
    ctx:egui::Context, window:Option<Window>, graphics:Option<Graphics>,
    input:Option<egui_winit::State>, app:Option<App>, info:egui::ViewportInfo,
    next:Option<Instant>, last_frame:Option<Instant>, queued:bool,
    background_at:Instant, safe_mode:bool, software:bool, failure:Option<String>,
}
impl Runner{
    fn frame_interval(&self)->Duration{
        self.graphics.as_ref().map_or(HARDWARE_FRAME_INTERVAL,|g|
            if g.software{SOFTWARE_FRAME_INTERVAL}else if g.legacy{LEGACY_FRAME_INTERVAL}else{HARDWARE_FRAME_INTERVAL})
    }
    fn schedule(&mut self,when:Instant){
        self.next=Some(self.next.map_or(when,|old|old.min(when)));
    }
    fn minimized(&self)->bool{
        self.window.as_ref().is_some_and(|w|w.is_minimized()==Some(true)||w.inner_size().width==0||w.inner_size().height==0)
    }
    fn fail(&mut self,el:&ActiveEventLoop,e:String){self.failure=Some(e);el.exit();}
    fn initialize(&mut self,el:&ActiveEventLoop)->Result<()>{
        let attrs=egui_winit::create_winit_window_attributes(&self.ctx,el,app_viewport());
        let window=el.create_window(attrs).map_err(err)?;
        let graphics=Graphics::new(&window,self.software)?;
        egui_winit::update_viewport_info(&mut self.info,&self.ctx,&window,true);
        let input=egui_winit::State::new(self.ctx.clone(),egui::ViewportId::ROOT,&window,
            Some(window.scale_factor() as f32),window.theme(),Some(8192));
        startup_log(if graphics.software{"Graphics initialized: dx11 (WARP software)"}else{"Graphics initialized: dx11 (native hardware)"});
        APP_CREATION_ENTERED.store(true,Ordering::Release);
        // Older hardware uses the same low-frequency visual update policy as R4,
        // while the MIDI engine continues to run independently and at full speed.
        let app=App::new_for(&self.ctx,self.safe_mode,graphics.legacy||graphics.software);
        self.graphics=Some(graphics);
        self.app=Some(app);
        self.input=Some(input);
        self.window=Some(window);
        self.schedule(Instant::now());
        Ok(())
    }
    fn frame(&mut self)->Result<()>{
        let window=self.window.as_ref().ok_or("Missing window")?;
        let graphics=self.graphics.as_mut().ok_or("Missing graphics")?;
        let input=self.input.as_mut().ok_or("Missing input")?;
        let app=self.app.as_mut().ok_or("Missing application")?;
        let size=window.inner_size();
        graphics.resize(size.width,size.height)?;
        egui_winit::update_viewport_info(&mut self.info,&self.ctx,window,false);
        let mut raw=input.take_egui_input(window);
        raw.viewports.insert(egui::ViewportId::ROOT,self.info.clone());
        let output=self.ctx.run(raw,|ctx|app.update_ui(ctx));
        let (output,platform,mut viewports)=egui_directx11::split_output(output);
        input.handle_platform_output(window,platform);
        let mut repaint=None;
        if let Some(root)=viewports.remove(&egui::ViewportId::ROOT){
            let mut actions=Default::default();
            egui_winit::process_viewport_commands(&self.ctx,&mut self.info,root.commands,window,&mut actions);
            repaint=Instant::now().checked_add(root.repaint_delay);
        }
        graphics.render(&self.ctx,output,window.scale_factor() as f32)?;
        self.last_frame=Some(Instant::now());
        if let Some(t)=repaint{self.schedule(t)}
        Ok(())
    }
}
impl ApplicationHandler<Repaint> for Runner{
    fn resumed(&mut self,el:&ActiveEventLoop){
        if self.window.is_none(){if let Err(e)=self.initialize(el){self.fail(el,e)}}
        else{self.schedule(Instant::now())}
    }
    fn user_event(&mut self,_el:&ActiveEventLoop,event:Repaint){
        let current=self.ctx.cumulative_pass_nr_for(egui::ViewportId::ROOT);
        if current==event.pass||current==event.pass.saturating_add(1){self.schedule(event.when);}
    }
    fn window_event(&mut self,el:&ActiveEventLoop,id:WindowId,event:WindowEvent){
        let Some(window)=self.window.as_ref() else{return};
        if id!=window.id(){return}
        if matches!(event,WindowEvent::CloseRequested|WindowEvent::Destroyed){el.exit();return}
        if matches!(event,WindowEvent::RedrawRequested){
            self.queued=false;
            if self.minimized(){return}
            let now=Instant::now();
            if self.last_frame.is_some_and(|last|now<last+self.frame_interval()){
                self.schedule(now);return
            }
            if self.next.is_some_and(|t|t<=now){self.next=None}
            if let Err(e)=self.frame(){self.fail(el,e)}
            return
        }
        let repaint=self.input.as_mut().is_some_and(|i|i.on_window_event(window,&event).repaint);
        if repaint||matches!(event,WindowEvent::Resized(_)|WindowEvent::ScaleFactorChanged{..}|WindowEvent::Focused(_)|WindowEvent::Occluded(_)){
            self.schedule(Instant::now());
        }
    }
    fn about_to_wait(&mut self,el:&ActiveEventLoop){
        if self.window.is_none(){el.set_control_flow(ControlFlow::Wait);return}
        let now=Instant::now();
        if self.minimized(){
            self.queued=false;
            // No GPU work while hidden. Keep global shortcuts and MIDI reports
            // responsive even if the egui context has no new paint pass.
            if now>=self.background_at||self.next.is_some_and(|t|t<=now){
                if let Some(app)=self.app.as_mut(){app.background_tick(&self.ctx)}
                self.next=None;
                self.background_at=now+Duration::from_millis(100);
            }
            let due=self.next.map_or(self.background_at,|t|t.min(self.background_at));
            el.set_control_flow(ControlFlow::WaitUntil(due));return
        }
        if self.queued{el.set_control_flow(ControlFlow::Wait);return}
        if let Some(due)=self.next{
            let due=self.last_frame.map_or(due,|last|due.max(last+self.frame_interval()));
            if now>=due{
                if let Some(w)=&self.window{w.request_redraw();self.queued=true}
                el.set_control_flow(ControlFlow::Wait);
            }else{el.set_control_flow(ControlFlow::WaitUntil(due))}
        }else{el.set_control_flow(ControlFlow::Wait)}
    }
}
pub fn run(safe_mode:bool,software:bool)->Result<()>{
    let el=EventLoop::<Repaint>::with_user_event().build().map_err(err)?;
    let proxy=el.create_proxy();
    let ctx=egui::Context::default();
    ctx.set_request_repaint_callback(move|r|{
        if r.viewport_id==egui::ViewportId::ROOT{
            if let Some(when)=Instant::now().checked_add(r.delay){
                let _=proxy.send_event(Repaint{when,pass:r.current_cumulative_pass_nr});
            }
        }
    });
    let mut runner=Runner{ctx,window:None,graphics:None,input:None,app:None,info:Default::default(),
        next:None,last_frame:None,queued:false,background_at:Instant::now(),safe_mode,software,failure:None};
    el.run_app(&mut runner).map_err(err)?;
    if let Some(e)=runner.failure.take(){Err(e)}else{Ok(())}
}
