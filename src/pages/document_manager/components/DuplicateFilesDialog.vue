<template>
  <el-dialog
    v-model="visible"
    :title="t('documentManager.duplicateTitle')"
    class="dup-dialog"
    width="700px"
  >
    <div
      v-loading="loading"
      class="dup-body"
    >
      <div
        v-if="!loading && groups.length === 0"
        class="dup-empty"
      >
        {{ t('documentManager.duplicateEmpty') }}
      </div>

      <div
        v-for="group in groups"
        :key="group.fileHash"
        class="dup-group"
      >
        <div class="dup-group-head">
          <span class="dup-count">
            {{ t('documentManager.duplicateCount', {count: group.files.length}) }}
          </span>
          <span class="dup-waste">
            {{ t('documentManager.duplicateWaste', {size: formatSize(group.wasteBytes)}) }}
          </span>
        </div>

        <div
          v-for="(file, index) in group.files"
          :key="file.id"
          class="dup-file"
        >
          <span
            class="dup-name"
            :title="file.sourcePath || file.managedPath"
          >{{ file.fileName }}</span>
          <span class="dup-size">{{ formatSize(file.fileSize) }}</span>
          <span
            v-if="index === 0"
            class="dup-keep"
          >{{ t('documentManager.duplicateKeep') }}</span>
          <template v-else>
            <button
              class="dup-link"
              @click="reveal(file)"
            >
              {{ t('documentManager.duplicateReveal') }}
            </button>
            <button
              class="dup-link danger"
              @click="unindex(group, file)"
            >
              {{ t('documentManager.duplicateUnindex') }}
            </button>
          </template>
        </div>
      </div>
    </div>

    <template #footer>
      <div class="dup-footer">
        <span class="dup-hint">{{ t('documentManager.duplicateHint') }}</span>
        <el-button @click="visible = false">
          {{ t('documentManager.close') }}
        </el-button>
      </div>
    </template>
  </el-dialog>
</template>

<script setup>
import {computed, ref, watch} from 'vue'
import {useI18n} from 'vue-i18n'
import {ElMessage, ElMessageBox} from 'element-plus'
import {DocumentService} from '@/services/ipc.js'

const props = defineProps({
  modelValue: {
    type: Boolean,
    default: false
  }
})
const emit = defineEmits(['update:modelValue', 'changed'])

const {t} = useI18n()

const visible = computed({
  get: () => props.modelValue,
  set: (value) => emit('update:modelValue', value)
})

const loading = ref(false)
const groups = ref([])

function formatSize(bytes) {
  const size = Number(bytes) || 0
  if (size < 1024) return `${size} B`
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} KB`
  if (size < 1024 * 1024 * 1024) return `${(size / 1024 / 1024).toFixed(1)} MB`
  return `${(size / 1024 / 1024 / 1024).toFixed(2)} GB`
}

async function loadGroups() {
  loading.value = true
  try {
    groups.value = await DocumentService.getDuplicateDocFiles()
  } catch (error) {
    ElMessage.error(String(error))
    groups.value = []
  } finally {
    loading.value = false
  }
}

watch(visible, (open) => {
  if (open) loadGroups()
})

function reveal(file) {
  DocumentService.openFolder(file.id).catch((error) => ElMessage.error(String(error)))
}

async function unindex(group, file) {
  try {
    await ElMessageBox.confirm(
      t('documentManager.duplicateUnindexConfirm', {name: file.fileName}),
      t('documentManager.duplicateUnindex'),
      {type: 'warning', confirmButtonText: t('documentManager.duplicateUnindex'), cancelButtonText: t('common.cancel')}
    )
  } catch {
    return
  }
  try {
    // deleteFile=false：只删索引记录，磁盘文件保留（仓库模式还会回搬到原路径）
    await DocumentService.deleteDoc(file.id, false)
    const target = groups.value.find((item) => item.fileHash === group.fileHash)
    if (target) {
      target.files = target.files.filter((item) => item.id !== file.id)
      if (target.files.length < 2) {
        groups.value = groups.value.filter((item) => item.fileHash !== group.fileHash)
      }
    }
    emit('changed')
  } catch (error) {
    ElMessage.error(String(error))
  }
}
</script>

<style scoped>
.dup-body {
  min-height: 120px;
  max-height: 56vh;
  overflow-y: auto;
}

.dup-empty {
  padding: 28px 0;
  text-align: center;
  font-size: 13px;
  color: var(--fy-text-muted);
}

.dup-group {
  padding: 12px 0;
  border-bottom: 1px solid var(--fy-border-light);
}

.dup-group:last-child {
  border-bottom: none;
}

.dup-group-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 12px;
  color: var(--fy-text-secondary);
  margin-bottom: 6px;
}

.dup-waste {
  color: var(--fy-text-muted);
}

.dup-file {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 5px 0;
  font-size: 12.5px;
}

.dup-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--fy-text-primary);
}

.dup-size {
  width: 70px;
  text-align: right;
  color: var(--fy-text-muted);
  font-variant-numeric: tabular-nums;
}

.dup-keep {
  width: 44px;
  text-align: center;
  font-size: 11.5px;
  color: var(--fy-text-muted);
  border: 1px solid var(--fy-border-light);
  border-radius: 4px;
  padding: 1px 0;
}

.dup-link {
  border: none;
  background: none;
  padding: 0;
  font-size: 12.5px;
  color: var(--fy-text-secondary);
  cursor: pointer;
}

.dup-link:hover {
  color: var(--fy-text-primary);
}

.dup-link.danger:hover {
  color: var(--fy-danger, #e05b5b);
}

.dup-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
}

.dup-hint {
  font-size: 12px;
  color: var(--fy-text-muted);
}
</style>
