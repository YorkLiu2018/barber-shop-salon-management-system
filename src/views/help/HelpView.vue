<script setup lang="ts">
import { NAlert, NCard, NDivider, NTag } from 'naive-ui'
</script>

<template>
  <div class="app-page help-page">
    <n-card :bordered="false" class="help-card">
      <div class="help-head">
        <div>
          <h1>使用说明</h1>
          <p>理发店会员管理系统 · 单机本地版 · 数据保存在本机</p>
        </div>
        <n-tag type="info" round>建议首次使用前阅读</n-tag>
      </div>

      <n-alert type="warning" :bordered="false" class="help-alert">
        数据备份是保护会员余额和流水的最后一道防线。请在每天营业结束后备份一次，并至少保留一份在 U 盘或其他电脑上。
      </n-alert>

      <n-divider title-placement="left">1. 安装与部署环境</n-divider>
      <ul class="help-list">
        <li><strong>操作系统：</strong>Windows 10 / 11 x64（不支持 32 位系统）。</li>
        <li><strong>硬件建议：</strong>内存 4 GB 以上，安装及数据盘预留 500 MB 以上空间。</li>
        <li><strong>运行环境：</strong>安装包已内置 WebView2 离线安装程序，无需额外安装数据库、Node.js 或运行库。</li>
        <li><strong>网络：</strong>运行时不需要联网；断网不影响登录、收银、报表、备份和导出。</li>
        <li><strong>安装：</strong>双击 NSIS 安装包，按提示完成安装；也可直接使用绿色主程序。</li>
        <li><strong>数据位置：</strong><code>%APPDATA%\com.salon.manager\salon.db</code>。数据库不在安装目录，升级/卸载不会删除业务数据。</li>
        <li><strong>日志位置：</strong><code>%LOCALAPPDATA%\com.salon.manager\logs</code>。</li>
      </ul>

      <n-divider title-placement="left">2. 首次使用</n-divider>
      <ol class="help-list">
        <li>启动应用，进入“首次初始化”。</li>
        <li>填写店名、管理员姓名、登录用户名和至少 8 位密码；完成后自动登录。</li>
        <li>打开“服务项目”，创建剪发、洗剪吹等项目及单价。</li>
        <li>打开“员工管理”，为店员创建账号（可选）。</li>
        <li>建议立即在“系统设置 → 备份与恢复”做第一次备份。</li>
      </ol>

      <n-divider title-placement="left">3. 登录与权限</n-divider>
      <ul class="help-list">
        <li><strong>管理员：</strong>可管理员工、服务项目、退款、调账、查看全量流水/报表/审计、备份恢复、修改店名。</li>
        <li><strong>店员：</strong>可搜索客户、开卡、充值、消费、查看客户最近流水；不能退款、调账、管理员工或查看全量报表。</li>
        <li>顶栏“修改密码”可供所有员工修改自己的密码；忘记管理员密码需在应用关闭后用安装目录的 <code>reset-admin.exe</code> 重置。</li>
        <li>停用员工后该账号立即无法登录；最后一个启用管理员不能被停用或降级。</li>
      </ul>

      <n-divider title-placement="left">4. 客户与会员卡</n-divider>
      <ul class="help-list">
        <li>客户管理 → 新增客户：姓名和 11 位手机号必填，手机号全店唯一；系统自动开卡，卡号形如 <code>C000001</code>。</li>
        <li>收银台可按姓名、完整手机号或手机号后四位搜索客户。</li>
        <li>客户可编辑、停用/启用；停用不会删除数据，但停用客户不能充值、消费、退款或调账。</li>
        <li>客户详情页显示余额、累计充值/消费和最近 20 条流水。</li>
      </ul>

      <n-divider title-placement="left">5. 收银台操作</n-divider>
      <ol class="help-list">
        <li>搜索并选择客户，确认姓名、手机号和当前余额。</li>
        <li><strong>消费：</strong>选择“消费（按项目）”，点击服务项目加入本次消费，用 −/+ 调整数量；或切换“消费（手动金额）”直接输入金额。项目与手动金额只能二选一。</li>
        <li>点击“确认消费”，核对客户、项目、扣款金额和消费后余额，再确认扣款。</li>
        <li><strong>充值：</strong>切换“充值”，输入实收金额和赠送金额，选择支付方式；核对到账金额后确认。</li>
        <li><strong>余额不足：</strong>管理员填写授权原因；店员必须输入一名启用状态管理员的用户名、密码和原因，授权记录会写入审计日志。</li>
        <li>快捷键：<code>Alt+1</code> 按项目消费、<code>Alt+2</code> 手动金额、<code>Alt+3</code> 充值、<code>Esc</code> 关闭确认弹窗。</li>
        <li>收银台下方“客户消费统计”可按年度/月度/季度查看选中客户的消费曲线、消费总额、笔数、平均每笔和退款金额。</li>
      </ol>

      <n-divider title-placement="left">6. 流水、退款与调账</n-divider>
      <ul class="help-list">
        <li>“流水查询”仅管理员可见，可按类型、客户、操作员、日期筛选，点击“详情”查看消费项目快照。</li>
        <li>退款：只能针对消费流水，累计退款不能超过原消费金额；退款生成新流水，原消费不变，金额退回会员卡余额。</li>
        <li>调账：管理员直接增加或减少余额，必须填写原因；调账不改变累计充值/消费。</li>
        <li>所有充值、消费、退款、调账均使用整数分和数据库事务，重复提交由幂等键保护。</li>
      </ul>

      <n-divider title-placement="left">7. 报表与审计</n-divider>
      <ul class="help-list">
        <li>报表页显示今日/本月充值、赠送、消费、退款、调账、新增客户和交易笔数，并提供近 7/30 天趋势、余额排行、员工操作和项目销量。</li>
        <li>报表按运行电脑的本地时区统计；修改系统时区可能影响历史日界展示。</li>
        <li>审计日志记录登录、客户、员工、充值、消费、退款、调账、备份恢复和导出等关键操作，不能删除。</li>
      </ul>

      <n-divider title-placement="left">8. 数据备份与恢复（重点）</n-divider>
      <n-alert type="error" :bordered="false" class="help-alert">
        备份不是可选项。电脑损坏、误操作、病毒或磁盘故障都可能导致数据永久丢失；没有备份时，任何软件都无法恢复。
      </n-alert>
      <ol class="help-list">
        <li><strong>手动备份：</strong>系统设置 → 备份与恢复 → “一键备份到文件夹”，选择 U 盘、移动硬盘或云盘同步目录。</li>
        <li>备份文件名带时间戳，例如 <code>salon-backup-20261213-210000.db</code>；建议保留最近至少 7 份。</li>
        <li>应用启动时如超过 7 天未备份会显示提醒；首次使用应立即备份一次。</li>
        <li><strong>恢复：</strong>系统设置 → “从备份恢复”，选择 .db 文件并输入当前管理员密码；系统会先自动备份当前数据库，再恢复，成功后要求重新登录。</li>
        <li>恢复会替换当前全部客户、流水、员工和审计数据，操作前确认备份文件来源和时间。</li>
        <li>恢复前自动备份位于 <code>%APPDATA%\com.salon.manager\backups</code>，如恢复失败可用它核对。</li>
        <li>如果系统提示“数据安全模式”，说明会员卡余额与流水不一致，资金操作会被阻断；请恢复通过校验的备份或联系维护人员，不能靠调账自行修复。</li>
      </ol>

      <n-divider title-placement="left">9. CSV 导出与管理员密码重置</n-divider>
      <ul class="help-list">
        <li>系统设置 → 导出 CSV：可导出客户列表和全部流水；文件为 UTF-8，Excel 可直接打开。</li>
        <li>流水页可按当前筛选条件导出。</li>
        <li>管理员密码重置：关闭应用后运行安装目录的 <code>reset-admin.exe</code>，按提示输入新密码；应用运行期间工具会拒绝执行。</li>
      </ul>

      <n-divider title-placement="left">10. 常见问题</n-divider>
      <ul class="help-list">
        <li><strong>打不开或提示数据库错误：</strong>查看日志目录；不要手工删除数据库，先备份整个 <code>salon.db</code> 后联系维护人员。</li>
        <li><strong>换电脑：</strong>在新电脑安装后，用旧电脑的备份文件恢复；恢复后重新登录。</li>
        <li><strong>忘记管理员密码：</strong>使用关闭应用后的 <code>reset-admin.exe</code>。</li>
        <li><strong>金额显示异常：</strong>本系统金额以“分”为单位存储，不会因浮点数产生误差；请核对输入是否超过两位小数或超过单笔上限。</li>
      </ul>
    </n-card>
  </div>
</template>

<style scoped>
.help-page {
  max-width: 1100px;
}

.help-card {
  border-radius: 12px;
}

.help-head {
  display: flex;
  justify-content: space-between;
  gap: 16px;
  align-items: flex-start;
}

.help-head h1 {
  margin: 0;
  font-size: 26px;
}

.help-head p {
  margin: 8px 0 0;
  color: #6b7280;
}

.help-alert {
  margin-top: 16px;
  white-space: pre-line;
}

.help-list {
  margin: 8px 0;
  padding-left: 22px;
  color: #374151;
  line-height: 1.9;
}

.help-list li {
  margin-bottom: 4px;
}

code {
  background: #f1f5f9;
  border-radius: 4px;
  padding: 1px 5px;
  color: #1d4ed8;
  font-family: Consolas, "Courier New", monospace;
}
</style>
