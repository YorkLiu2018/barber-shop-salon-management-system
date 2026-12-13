import { createRouter, createWebHashHistory } from 'vue-router'
import AppLayout from '@/components/layout/AppLayout.vue'
import CashierView from '@/views/cashier/CashierView.vue'
import CustomerListView from '@/views/customers/CustomerListView.vue'
import CustomerDetailView from '@/views/customers/CustomerDetailView.vue'
import TransactionListView from '@/views/transactions/TransactionListView.vue'
import StaffListView from '@/views/staff/StaffListView.vue'
import ServiceItemListView from '@/views/service-items/ServiceItemListView.vue'
import AuditLogView from '@/views/audit/AuditLogView.vue'
import SettingsView from '@/views/settings/SettingsView.vue'
import HelpView from '@/views/help/HelpView.vue'
import ContactView from '@/views/contact/ContactView.vue'
import LoginView from '@/views/login/LoginView.vue'
import SetupView from '@/views/setup/SetupView.vue'
import NotFoundView from '@/views/NotFoundView.vue'
import { useAuthStore } from '@/stores/auth'

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    {
      path: '/',
      component: AppLayout,
      redirect: '/cashier',
      children: [
        {
          path: 'cashier',
          name: 'cashier',
          component: CashierView,
          meta: { title: '收银台' },
        },
        {
          path: 'customers',
          name: 'customers',
          component: CustomerListView,
          meta: { title: '客户管理' },
        },
        {
          path: 'customers/:id',
          name: 'customer-detail',
          component: CustomerDetailView,
          meta: { title: '客户详情' },
        },
        {
          path: 'transactions',
          name: 'transactions',
          component: TransactionListView,
          meta: { title: '流水查询', adminOnly: true },
        },
        {
          path: 'reports',
          name: 'reports',
          component: () => import('@/views/reports/ReportsView.vue'),
          meta: { title: '报表', adminOnly: true },
        },
        {
          path: 'staff',
          name: 'staff',
          component: StaffListView,
          meta: { title: '员工管理', adminOnly: true },
        },
        {
          path: 'service-items',
          name: 'service-items',
          component: ServiceItemListView,
          meta: { title: '服务项目', adminOnly: true },
        },
        {
          path: 'audit-logs',
          name: 'audit-logs',
          component: AuditLogView,
          meta: { title: '审计日志', adminOnly: true },
        },
        {
          path: 'settings',
          name: 'settings',
          component: SettingsView,
          meta: { title: '系统设置', adminOnly: true },
        },
        {
          path: 'help',
          name: 'help',
          component: HelpView,
          meta: { title: '使用说明' },
        },
        {
          path: 'contact',
          name: 'contact',
          component: ContactView,
          meta: { title: '联系我们' },
        },
      ],
    },
    {
      path: '/login',
      name: 'login',
      component: LoginView,
      meta: { public: true, title: '登录' },
    },
    {
      path: '/setup',
      name: 'setup',
      component: SetupView,
      meta: { public: true, title: '首次初始化' },
    },
    {
      path: '/:pathMatch(.*)*',
      name: 'not-found',
      component: NotFoundView,
      meta: { public: true, title: '页面不存在' },
    },
  ],
})

router.beforeEach(async (to) => {
  const auth = useAuthStore()
  if (!auth.ready) await auth.initialize()

  if (to.meta.public) {
    if (to.name === 'login') {
      if (!auth.setupStatus?.initialized) return '/setup'
      if (auth.session) return '/cashier'
    }
    if (to.name === 'setup' && auth.setupStatus?.initialized) {
      return auth.session ? '/cashier' : '/login'
    }
    return true
  }

  if (!auth.setupStatus?.initialized) return '/setup'
  if (!auth.session) return { name: 'login', query: { redirect: to.fullPath } }
  if (to.meta.adminOnly && !auth.isAdmin) return '/cashier'
  return true
})

router.afterEach((to) => {
  document.title = `${String(to.meta.title ?? '理发店会员管理系统')} - 理发店会员管理系统`
})

export default router
