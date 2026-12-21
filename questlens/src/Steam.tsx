import {useState,useEffect,useRef} from 'react'
import {invoke} from '@tauri-apps/api/core'
import './steam.css'
type Row={name:string,ok:boolean,msg:string,ms:number,ip?:string,resolved?:boolean}
const call=(key:string,arg='')=>invoke<string>('steam_action',{key,arg})
export function Steam(){
 const [rows,set]=useState<Row[]>([]),[status,state]=useState(''),[note,say]=useState(''),[busy,wait]=useState(false),[history,save]=useState<string[][]>([]),[custom,change]=useState(''),[watch,toggle]=useState(false)
 const lock=useRef(false)
 const failed=rows.length>0&&!rows.find(r=>r.name==='Store')?.ok
 const reached=rows.some(r=>r.resolved)
 const best=rows.filter(x=>x.ip&&x.ok).sort((a,b)=>a.ms-b.ms)[0]
 async function run(key:string,arg=''){
 if(lock.current)return
 lock.current=true;wait(true);say(key==='check'?'Đang kiểm tra HTTPS và DNS…':'Đang xử lý…')
 try{
 if(key==='check'){
 const data=await invoke<Row[]>('steam_check',{custom});set(data)
 say(data[0]?.ok?'Trang Store phản hồi. Nếu Steam vẫn lỗi, thử thoát hẳn Steam rồi mở lại.':data[0]?.msg.startsWith('HTTP 5')?'Máy chủ trả lỗi 5xx. Có thể đang bảo trì. Hãy thử lại sau.':'Xem DNS Store và TCP Store 443 để xác định bước gặp lỗi.')
 }else if(key==='history'){save(JSON.parse(await call(key)));say('100 lần kiểm tra gần nhất trên máy này.')}
 else if(key==='open'){
 const data=await invoke<Row[]>('steam_check',{custom});set(data)
 say(await call('open'))
 }
 else {say(await call(key,arg));if(key==='watch')toggle(arg==='on')}
 state(await call('status'))
 }catch(e){say(String(e))}finally{wait(false);lock.current=false}
 }
 useEffect(()=>{
    run('check')
    call('watching').then(v=>toggle(v==='on')).catch(e=>say(String(e)))
    const timer=setInterval(()=>{if(!lock.current)call('status').then(state).catch(()=>{})},30000)
    return ()=>clearInterval(timer)
 },[])
 const start=status.includes('Tự khởi động')
 return <div className="steam-panel"><header><strong>Steam • Kết nối</strong><span>{status.replaceAll('\n',' · ')}</span></header>
 <section><h1>{busy?'Vui lòng chờ…':rows[0]?.ok?'Store phản hồi qua HTTPS':'Kiểm tra kết nối Store'}</h1>
 {failed&&!best&&<div className="steam-warning"><b>{reached?'DNS đã trả IP nhưng Store vẫn lỗi.':'Chưa tìm được DNS kết nối thành công.'}</b>
 <p>{rows.some(r=>r.msg.includes('-101'))?'Phát hiện kết nối bị đặt lại (-101). ':''}Hãy thử điểm phát 4G/5G trên cùng máy, tắt Wi-Fi trên điện thoại để dùng dữ liệu di động. Nếu đang dùng dây mạng, ngắt dây khi không chơi game. Tạm dừng tải game để tránh tốn data.</p>
 <button disabled={busy} onClick={()=>run('wifi')}>Mở cài đặt Wi-Fi</button></div>}
 <p role="status">{note}</p>
 <fieldset disabled={busy}>
 <button data-variant="default" hidden={!best} disabled={!best} onClick={()=>{if(window.confirm('Dùng DNS '+best.ip+' cho store.steampowered.com trên Windows khoảng 30 phút? Thao tác cần quyền quản trị và xóa bộ nhớ đệm DNS.'))run('repair',best.ip!)}}>Sửa và mở Store trong Steam</button>
 <button onClick={()=>run('open')} data-variant={best?'outline':'default'}>Thử lại và mở Store</button><button onClick={()=>run('check')}>Kiểm tra lại</button><button onClick={()=>run('undo')}>Khôi phục DNS</button>
 </fieldset></section>
 <article>{['Dịch vụ & giao thức','DNS + kiểm tra Store'].map((title,i)=><div key={title}><h3>{title}</h3>{rows.filter(r=>(r.ip!==undefined)===!!i).map(r=><div className="row" key={r.name}><b>{r.name}</b><span className={r.ok?'good':'bad'}>{r.msg}</span><small>{r.ms} ms</small></div>)}</div>)}</article>
 <p>{best?'Đề xuất '+best.name+' · '+best.ip:'Chưa có DNS IPv4 đạt yêu cầu.'} Google DoH chỉ dùng để đối chiếu.</p>
 <fieldset disabled={busy}><input placeholder="DNS IPv4 tùy chỉnh" value={custom} onChange={e=>change(e.target.value.trim())}/><button onClick={()=>run('check')}>Đo lại</button>
 <button onClick={()=>run('history')}>Lịch sử</button><button onClick={()=>run('export')}>Xuất JSON</button></fieldset>
 <p><label><input type="checkbox" checked={watch} disabled={busy} onChange={e=>run("watch",e.target.checked?"on":"off")}/> Kiểm tra khi mở Steam và mỗi 15 phút</label>　<label><input type="checkbox" checked={start} disabled={busy} onChange={()=>run('startup',start?'off':'on')}/> Mở QuestLens cùng Windows</label></p>
 <small>Theo dõi vẫn chạy khi thu QuestLens vào khay. Các phép thử gửi truy vấn đến dịch vụ DNS bên trên. Không kiểm tra tài khoản.</small>
 {history.map(([time,data],i)=><details key={i}><summary>{time} · {JSON.parse(data)[0]?.msg}</summary>{(JSON.parse(data) as Row[]).map(r=><p key={r.name}>{r.name} · {r.msg} · {r.ms} ms</p>)}</details>)}</div>
}
