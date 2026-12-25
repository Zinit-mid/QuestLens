import { useState, useEffect, useRef } from 'react'
import { invoke } from '@tauri-apps/api/core'
import './steam.css'

type Row = { name: string; ok: boolean; msg: string; ms: number; ip?: string; resolved?: boolean }
const call = (key: string, arg = '') => invoke<string>('steam_action', { key, arg })

export function Steam() {
  const [rows, set] = useState<Row[]>([])
  const [status, state] = useState('')
  const [note, say] = useState('')
  const [busy, wait] = useState(false)
  const [history, save] = useState<string[][]>([])
  const [custom, change] = useState('')
  const [watch, toggle] = useState(false)
  const [chosenIp, pickIp] = useState('')
  const [confirming, askConfirm] = useState(false)
  const lock = useRef(false)

  const failed = rows.length > 0 && !rows.find((r) => r.name === 'Store')?.ok
  const hostsBad = rows.some((r) => r.name === 'File hosts' && !r.ok)
  const reached = rows.some((r) => r.resolved)
  const working = rows.filter((x) => x.ip && x.ok).sort((a, b) => a.ms - b.ms)
  const best = working.find((x) => x.ip === chosenIp) || working[0]

  async function run(key: string, arg = '') {
    if (lock.current) return
    lock.current = true
    askConfirm(false)
    wait(true)
    say(
      key === 'check'
        ? 'Đang kiểm tra HTTPS và DNS…'
        : key === 'open'
          ? 'Đang kiểm tra nhanh Store và mở Steam…'
          : key === 'repair'
            ? 'Đang xin quyền quản trị (UAC) và áp dụng DNS cho Steam…'
            : key === 'undo'
              ? 'Đang khôi phục DNS về trạng thái ban đầu…'
              : 'Đang xử lý…',
    )
    try {
      if (key === 'check') {
        const data = await invoke<Row[]>('steam_check', { custom })
        set(data)
        const store = data.find((r) => r.name === 'Store')
        say(
          store?.ok
            ? 'Trang Store phản hồi. Nếu Steam vẫn lỗi, thử thoát hẳn Steam rồi mở lại.'
            : store?.msg.startsWith('HTTP 5')
              ? 'Máy chủ trả lỗi 5xx. Có thể đang bảo trì. Hãy thử lại sau.'
              : 'Xem DNS Store và TCP Store 443 để xác định bước gặp lỗi.',
        )
      } else if (key === 'history') {
        save(JSON.parse(await call(key)))
        say('100 lần kiểm tra gần nhất trên máy này.')
      } else if (key === 'open') {
        const result = await call('open')
        say(result)
        set((prev) =>
          prev.map((r) => (r.name === 'Store' ? { ...r, ok: true, msg: 'HTTP 200' } : r)),
        )
        void invoke<Row[]>('steam_check', { custom })
          .then(set)
          .catch(() => {})
        void call('status')
          .then(state)
          .catch(() => {})
        return
      } else if (key === 'repair' || key === 'undo') {
        const result = await call(key, arg)
        say(result)
        void invoke<Row[]>('steam_check', { custom })
          .then(set)
          .catch(() => {})
      } else {
        say(await call(key, arg))
        if (key === 'watch') toggle(arg === 'on')
      }
      state(await call('status'))
    } catch (e) {
      say(String(e))
    } finally {
      wait(false)
      lock.current = false
    }
  }

  useEffect(() => {
    run('check')
    call('watching')
      .then((v) => toggle(v === 'on'))
      .catch((e) => say(String(e)))
    const timer = setInterval(() => {
      if (!lock.current) call('status').then(state).catch(() => {})
    }, 30000)
    return () => clearInterval(timer)
  }, [])

  const start = status.includes('Tự khởi động')

  return (
    <div className="steam-panel">
      <header>
        <strong>Steam • Kết nối</strong>
        <span>{status.replaceAll('\n', ' · ')}</span>
      </header>
      <section>
        <h1>
          {busy
            ? 'Vui lòng chờ…'
            : rows.find((r) => r.name === 'Store')?.ok
              ? 'Store phản hồi qua HTTPS'
              : 'Kiểm tra kết nối Store'}
        </h1>
        {hostsBad && (
          <div className="steam-warning">
            <b>Phát hiện dòng trỏ Steam trong file hosts của Windows.</b>
            <p>
              File hosts được ưu tiên cao hơn DNS. Hãy xóa các dòng chứa steampowered.com /
              steamcommunity.com trong C:\Windows\System32\drivers\etc\hosts trước khi thử lại.
            </p>
          </div>
        )}
        {failed && !best && (
          <div className="steam-warning">
            <b>{reached ? 'DNS đã trả IP nhưng Store vẫn lỗi.' : 'Chưa tìm được DNS kết nối thành công.'}</b>
            <p>
              {rows.some((r) => r.msg.includes('-101')) ? 'Phát hiện kết nối bị đặt lại (-101). ' : ''}
              Hãy thử điểm phát 4G/5G trên cùng máy, tắt Wi-Fi trên điện thoại để dùng dữ liệu di động.
              Nếu đang dùng dây mạng, ngắt dây khi không chơi game. Tạm dừng tải game để tránh tốn data.
            </p>
            <button disabled={busy} onClick={() => run('wifi')}>
              Mở cài đặt Wi-Fi
            </button>
          </div>
        )}
        <p role="status">{note}</p>
        <fieldset disabled={busy}>
          <button
            data-variant="default"
            hidden={!best}
            disabled={!best}
            onClick={() => askConfirm(true)}
          >
            Sửa và mở Store trong Steam
          </button>
          <button onClick={() => run('open')} data-variant={best ? 'outline' : 'default'}>
            Thử lại và mở Store
          </button>
          <button onClick={() => run('check')}>Kiểm tra lại</button>
          <button onClick={() => run('undo')}>Khôi phục DNS</button>
        </fieldset>
        {confirming && best && (
          <div className="steam-confirm" role="alertdialog" aria-label="Xác nhận áp dụng DNS">
            <p>
              Áp dụng DNS <b>{best.name} ({best.ip})</b> cho Steam trên Windows? Thao tác cần quyền
              quản trị (UAC), ưu tiên quy tắc Windows cho Steam và tự dự phòng sang DNS card mạng
              (IPv4/IPv6) nếu cần, sau đó làm mới trình duyệt Steam.
            </p>
            <fieldset disabled={busy}>
              <button data-variant="default" onClick={() => run('repair', best.ip!)}>
                Xác nhận áp dụng DNS
              </button>
              <button onClick={() => askConfirm(false)}>Hủy</button>
            </fieldset>
          </div>
        )}
      </section>
      <article>
        {['Dịch vụ & giao thức', 'DNS + kiểm tra Store'].map((title, i) => (
          <div key={title}>
            <h3>{title}</h3>
            {rows
              .filter((r) => (r.ip !== undefined) === !!i)
              .map((r) => {
                const selectable = !!i && !!r.ip && r.ok
                const selected = selectable && best?.ip === r.ip
                return (
                  <div
                    className={`row${selectable ? ' selectable' : ''}${selected ? ' selected' : ''}`}
                    key={r.name}
                    onClick={selectable && !busy ? () => pickIp(r.ip!) : undefined}
                    title={selectable ? `Chọn ${r.name} (${r.ip})` : undefined}
                  >
                    <b>
                      {r.name}
                      {selected ? ' ✓' : ''}
                    </b>
                    <span className={r.ok ? 'good' : 'bad'}>{r.msg}</span>
                    <small>{r.ms} ms</small>
                  </div>
                )
              })}
          </div>
        ))}
      </article>
      <p>
        {best
          ? `Đang chọn ${best.name} · ${best.ip}${working.length > 1 ? ' (bấm vào DNS đạt HTTP 200 ở trên để đổi)' : ''}.`
          : 'Chưa có DNS IPv4 đạt yêu cầu.'}{' '}
        Google DoH chỉ dùng để đối chiếu.
      </p>
      <fieldset disabled={busy}>
        <input
          placeholder="DNS IPv4 tùy chỉnh"
          value={custom}
          onChange={(e) => change(e.target.value.trim())}
        />
        <button onClick={() => run('check')}>Đo lại</button>
        <button onClick={() => run('history')}>Lịch sử</button>
        <button onClick={() => run('export')}>Xuất JSON</button>
      </fieldset>
      <p>
        <label>
          <input
            type="checkbox"
            checked={watch}
            disabled={busy}
            onChange={(e) => run('watch', e.target.checked ? 'on' : 'off')}
          />{' '}
          Kiểm tra khi mở Steam và mỗi 15 phút
        </label>
        　
        <label>
          <input
            type="checkbox"
            checked={start}
            disabled={busy}
            onChange={() => run('startup', start ? 'off' : 'on')}
          />{' '}
          Mở QuestLens cùng Windows
        </label>
      </p>
      <small>
        Theo dõi vẫn chạy khi thu QuestLens vào khay. Các phép thử gửi truy vấn đến dịch vụ DNS bên
        trên. Không kiểm tra tài khoản.
      </small>
      {history.map(([time, data], i) => (
        <details key={i}>
          <summary>
            {time} · {JSON.parse(data)[0]?.msg}
          </summary>
          {(JSON.parse(data) as Row[]).map((r) => (
            <p key={r.name}>
              {r.name} · {r.msg} · {r.ms} ms
            </p>
          ))}
        </details>
      ))}
    </div>
  )
}
