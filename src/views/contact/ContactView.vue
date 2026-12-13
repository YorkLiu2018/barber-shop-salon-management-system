<script setup lang="ts">
import { NCard, NDescriptions, NDescriptionsItem, NTag } from 'naive-ui'
</script>

<template>
  <div class="app-page contact-page">
    <n-card :bordered="false" class="contact-card">
      <div class="contact-head">
        <div class="contact-avatar">刘</div>
        <div>
          <h1>联系我们</h1>
          <p>理发店会员管理系统 · 开发与维护</p>
        </div>
      </div>

      <n-descriptions :column="1" label-placement="left" bordered class="contact-info">
        <n-descriptions-item label="开发者">
          <strong>刘昌元</strong>
        </n-descriptions-item>
        <n-descriptions-item label="联系电话">
          <a href="tel:18226752209">18226752209</a>
        </n-descriptions-item>
        <n-descriptions-item label="联系邮箱">
          <a href="mailto:2295793834@qq.com">2295793834@qq.com</a>
        </n-descriptions-item>
        <n-descriptions-item label="服务内容">
          系统安装部署、使用咨询、数据恢复协助、功能定制
        </n-descriptions-item>
      </n-descriptions>

      <n-tag type="info" round class="contact-note">
        联系时请说明店名和问题，便于快速定位
      </n-tag>
    </n-card>
  </div>
</template>

<style scoped>
.contact-page {
  max-width: 760px;
}

.contact-card {
  border-radius: 12px;
}

.contact-head {
  display: flex;
  align-items: center;
  gap: 16px;
  margin-bottom: 20px;
}

.contact-avatar {
  width: 64px;
  height: 64px;
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: 18px;
  background: #2563eb;
  color: #ffffff;
  font-size: 28px;
  font-weight: 700;
}

.contact-head h1 {
  margin: 0;
  font-size: 26px;
}

.contact-head p {
  margin: 6px 0 0;
  color: #6b7280;
}

.contact-info {
  margin-bottom: 18px;
}

.contact-info a {
  color: #2563eb;
  text-decoration: none;
  font-weight: 600;
}

.contact-note {
  font-size: 13px;
}
</style>
