import { useT } from '../i18n/I18nContext';
import { useUpdater } from '../hooks/useUpdater';

export function UpdateButton() {
  const { t } = useT();
  const {
    state,
    availableVersion,
    progressPercent,
    errorMessage,
    checkForUpdates,
    installUpdate,
  } = useUpdater();

  const isUpdateAction = state === 'available' || state === 'downloading' || state === 'installing';
  const isBusy = state === 'checking' || state === 'downloading' || state === 'installing';

  let label = t('titlebar.check_update');
  let title = t('titlebar.check_update');

  switch (state) {
    case 'checking':
      label = t('titlebar.checking_update');
      title = label;
      break;
    case 'up_to_date':
      label = t('titlebar.up_to_date');
      title = label;
      break;
    case 'available':
      label = t('titlebar.update_now');
      title = availableVersion
        ? t('titlebar.update_available_tooltip', { version: availableVersion })
        : label;
      break;
    case 'downloading':
      label = progressPercent !== null
        ? `${t('titlebar.updating')} ${progressPercent}%`
        : t('titlebar.updating');
      title = label;
      break;
    case 'installing':
      label = t('titlebar.installing_update');
      title = label;
      break;
    case 'error':
      label = t('titlebar.update_error_short');
      title = errorMessage
        ? `${t('titlebar.update_error')}: ${errorMessage}`
        : t('titlebar.update_error');
      break;
    case 'idle':
    default:
      if (errorMessage) {
        title = `${t('titlebar.update_error')}: ${errorMessage}`;
      }
      break;
  }

  const handleClick = () => {
    if (isBusy) return;
    if (state === 'available') {
      void installUpdate();
    } else {
      void checkForUpdates();
    }
  };

  return (
    <button
      type="button"
      className={`update-btn ${isUpdateAction ? 'update-btn-available' : 'update-btn-check'}`}
      onClick={handleClick}
      onMouseDown={(e) => e.stopPropagation()}
      disabled={isBusy}
      title={title}
      aria-label={title}
    >
      {label}
    </button>
  );
}
