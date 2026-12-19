import { memo, useState } from '../../../../lib/teact/teact';
import { getActions } from '../../../../global';

import type { MorowSettings } from '../../../../morow/settings';
import type { LinkCheckReason } from '../../../../morow/tools';

import { createDefaultMorowSettings, normalizeMorowSettings } from '../../../../morow/settings';
import {
  analyzeLink,
  cleanText,
  decodeBase64Utf8,
  decodeUrl,
  encodeBase64,
  encodeUrl,
  generatePassword,
  generateUuid,
  parseProxyLink,
} from '../../../../morow/tools';
import { copyTextToClipboard } from '../../../../util/clipboard';

import useMorowLang from '../../../../hooks/useMorowLang';

import Button from '../../../ui/Button';
import Modal from '../../../ui/Modal';

export type MorowToolId =
  'cleanText'
  | 'checkLink'
  | 'proxyParser'
  | 'password'
  | 'codec'
  | 'uuid'
  | 'diagnostics'
  | 'settingsJson'
  | 'reset';

const TOOL_TITLE_KEYS: Record<MorowToolId, string> = {
  cleanText: 'toolCleanText',
  checkLink: 'toolCheckLink',
  proxyParser: 'toolProxyParser',
  password: 'toolPassword',
  codec: 'toolCodec',
  uuid: 'toolUuid',
  diagnostics: 'toolDiagnostics',
  settingsJson: 'toolSettingsJson',
  reset: 'toolReset',
};

const LINK_REASON_KEYS: Record<LinkCheckReason, string> = {
  punycode: 'linkReasonPunycode',
  ip: 'linkReasonIp',
  dangerousExtension: 'linkReasonDangerousExtension',
  shortener: 'linkReasonShortener',
  userInfo: 'linkReasonUserInfo',
  insecure: 'linkReasonInsecure',
  manySubdomains: 'linkReasonManySubdomains',
  suspiciousExtension: 'linkReasonSuspiciousExtension',
  suspiciousTld: 'linkReasonSuspiciousTld',
};

type OwnProps = {
  tool: MorowToolId;
  morow: MorowSettings;
  onClose: () => void;
};

type MorowToolMessage = {
  type: 'error' | 'success';
  text: string;
};

const MorowToolModal = ({
  tool,
  morow,
  onClose,
}: OwnProps) => {
  const { setMorowSettingOption } = getActions();
  const t = useMorowLang();

  const [input, setInput] = useState('');
  const [output, setOutput] = useState(() => (tool === 'diagnostics' ? buildDiagnostics(t, morow) : ''));
  const [message, setMessage] = useState<MorowToolMessage | undefined>();
  const [copied, setCopied] = useState(false);
  const [passwordLength, setPasswordLength] = useState(20);
  const [settingsJson, setSettingsJson] = useState(() => JSON.stringify(morow, undefined, 2));
  const [confirmReset, setConfirmReset] = useState(false);

  const isTextInputTool = tool === 'cleanText' || tool === 'checkLink' || tool === 'proxyParser' || tool === 'codec';
  const hasOutput = Boolean(output);

  const handleCopy = () => {
    if (!output || !copyTextToClipboard(output)) return;

    setCopied(true);
    window.setTimeout(() => setCopied(false), 1500);
  };

  const handleRun = () => {
    setMessage(undefined);

    if (tool === 'cleanText') {
      setOutput(cleanText(input));
      return;
    }

    if (tool === 'checkLink') {
      const result = analyzeLink(input);
      if (!result) {
        setMessage({ type: 'error', text: t('invalidUrl') });
        setOutput('');
        return;
      }

      const lines = [result.reasons.length ? t('linkRisk', { score: result.score }) : t('linkSafe')];
      if (result.reasons.length) {
        lines.push('', `${t('reasons')}:`);
        result.reasons.forEach((reason) => {
          lines.push(`• ${t(LINK_REASON_KEYS[reason])}`);
        });
      }
      lines.push('', result.url);
      setOutput(lines.join('\n'));
      return;
    }

    if (tool === 'proxyParser') {
      const parsed = parseProxyLink(input);
      if (!parsed) {
        setMessage({ type: 'error', text: t('proxyInvalid') });
        setOutput('');
        return;
      }

      const lines = [
        `${t('proxyKind')}: ${parsed.kind}`,
        `${t('proxyHost')}: ${parsed.host}`,
      ];
      if (parsed.port) lines.push(`${t('proxyPort')}: ${parsed.port}`);
      if (parsed.name) lines.push(`${t('proxyName')}: ${parsed.name}`);
      if (parsed.extra) lines.push(`${t('proxyExtra')}: ${parsed.extra}`);
      setOutput(lines.join('\n'));
      return;
    }

    if (tool === 'password') {
      setOutput(generatePassword(passwordLength));
      return;
    }

    if (tool === 'uuid') {
      setOutput(generateUuid());
      return;
    }

    if (tool === 'diagnostics') {
      setOutput(buildDiagnostics(t, morow));
      return;
    }

    if (tool === 'settingsJson') {
      try {
        const parsed = JSON.parse(settingsJson) as Partial<MorowSettings>;
        if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
          throw new Error('Invalid settings');
        }

        const normalized = normalizeMorowSettings(parsed);
        setMorowSettingOption(normalized);
        setSettingsJson(JSON.stringify(normalized, undefined, 2));
        setMessage({ type: 'success', text: t('settingsApplied') });
      } catch {
        setMessage({ type: 'error', text: t('settingsInvalid') });
      }
    }
  };

  const handleCodec = (mode: 'base64Encode' | 'base64Decode' | 'urlEncode' | 'urlDecode') => {
    setMessage(undefined);

    try {
      switch (mode) {
        case 'base64Encode':
          setOutput(encodeBase64(input));
          break;
        case 'base64Decode':
          setOutput(decodeBase64Utf8(input));
          break;
        case 'urlEncode':
          setOutput(encodeUrl(input));
          break;
        case 'urlDecode':
          setOutput(decodeUrl(input));
          break;
      }
    } catch {
      setMessage({ type: 'error', text: t('error') });
      setOutput('');
    }
  };

  const handleExportSettings = () => {
    setSettingsJson(JSON.stringify(morow, undefined, 2));
    setMessage({ type: 'success', text: t('settingsExport') });
  };

  const handleReset = () => {
    setMorowSettingOption(createDefaultMorowSettings());
    setConfirmReset(false);
    setMessage({ type: 'success', text: t('resetDone') });
  };

  function renderContent() {
    if (tool === 'reset') {
      return (
        <>
          <p className="morow-tool-hint">{t('resetConfirm')}</p>
          <div className="morow-inline-actions morow-inline-actions--padded">
            {!confirmReset ? (
              <Button size="smaller" color="danger" onClick={() => setConfirmReset(true)}>
                {t('resetTool')}
              </Button>
            ) : (
              <>
                <Button size="smaller" color="secondary" onClick={() => setConfirmReset(false)}>
                  {t('cancel')}
                </Button>
                <Button size="smaller" color="danger" onClick={handleReset}>
                  {t('confirmReset')}
                </Button>
              </>
            )}
          </div>
        </>
      );
    }

    if (tool === 'settingsJson') {
      return (
        <>
          <p className="morow-tool-hint">{t('settingsJsonToolDesc')}</p>
          <div className="morow-field">
            <textarea
              className="morow-textarea"
              value={settingsJson}
              onInput={(e) => setSettingsJson(e.currentTarget.value)}
              spellCheck={false}
            />
          </div>
          <div className="morow-inline-actions morow-inline-actions--padded">
            <Button size="smaller" color="secondary" onClick={handleExportSettings}>
              {t('settingsExport')}
            </Button>
            <Button size="smaller" color="primary" onClick={handleRun}>
              {t('settingsImport')}
            </Button>
          </div>
        </>
      );
    }

    if (tool === 'password') {
      return (
        <>
          <div className="morow-field">
            <label className="morow-field__label" htmlFor="morow-password-length">{t('length')}</label>
            <input
              id="morow-password-length"
              className="morow-input"
              type="number"
              min={8}
              max={128}
              value={passwordLength}
              onInput={(e) => {
                const value = Number(e.currentTarget.value);
                setPasswordLength(Number.isFinite(value) ? value : 20);
              }}
            />
          </div>
          <div className="morow-inline-actions morow-inline-actions--padded">
            <Button size="smaller" color="primary" onClick={handleRun}>
              {t('generate')}
            </Button>
            {hasOutput && (
              <Button size="smaller" color="secondary" onClick={handleCopy}>
                {copied ? t('copied') : t('copy')}
              </Button>
            )}
          </div>
        </>
      );
    }

    if (tool === 'uuid') {
      return (
        <>
          <p className="morow-tool-hint">{t('uuidToolDesc')}</p>
          <div className="morow-inline-actions morow-inline-actions--padded">
            <Button size="smaller" color="primary" onClick={handleRun}>
              {t('generate')}
            </Button>
            {hasOutput && (
              <Button size="smaller" color="secondary" onClick={handleCopy}>
                {copied ? t('copied') : t('copy')}
              </Button>
            )}
          </div>
        </>
      );
    }

    if (tool === 'diagnostics') {
      return (
        <>
          <div className="morow-inline-actions morow-inline-actions--padded">
            <Button size="smaller" color="secondary" onClick={handleCopy}>
              {copied ? t('copied') : t('diagnosticsCopy')}
            </Button>
          </div>
        </>
      );
    }

    return (
      <>
        <div className="morow-field">
          <textarea
            className="morow-textarea"
            value={input}
            onInput={(e) => setInput(e.currentTarget.value)}
            placeholder={t('inputPlaceholder')}
            spellCheck={false}
          />
        </div>
        <div className="morow-inline-actions morow-inline-actions--padded">
          {tool === 'codec' ? (
            <>
              <Button size="smaller" color="primary" onClick={() => handleCodec('base64Encode')}>
                Base64 →
              </Button>
              <Button size="smaller" color="secondary" onClick={() => handleCodec('base64Decode')}>
                ← Base64
              </Button>
              <Button size="smaller" color="primary" onClick={() => handleCodec('urlEncode')}>
                URL →
              </Button>
              <Button size="smaller" color="secondary" onClick={() => handleCodec('urlDecode')}>
                ← URL
              </Button>
            </>
          ) : (
            <Button size="smaller" color="primary" onClick={handleRun}>
              {t('run')}
            </Button>
          )}
          {isTextInputTool && hasOutput && (
            <Button size="smaller" color="secondary" onClick={handleCopy}>
              {copied ? t('copied') : t('copy')}
            </Button>
          )}
        </div>
      </>
    );
  }

  return (
    <Modal
      isOpen
      title={t(TOOL_TITLE_KEYS[tool])}
      hasCloseButton
      onClose={onClose}
      className="morow-tool-modal"
    >
      {renderContent()}
      {hasOutput && tool !== 'settingsJson' && (
        <div className="morow-tool-output">
          <pre className="morow-tool-output__text">{output}</pre>
        </div>
      )}
      {message && (
        <div className={message.type === 'error' ? 'morow-tool-error' : 'morow-tool-success'}>
          {message.text}
        </div>
      )}
    </Modal>
  );
};

function buildDiagnostics(t: (key: string, vars?: Record<string, string | number>) => string, morow: MorowSettings) {
  return [
    `${t('diagnosticsVersion')}: morowGram ${APP_VERSION} (${APP_BUILD})`,
    `${t('diagnosticsPlatform')}: ${navigator.platform || 'unknown'}`,
    `${t('diagnosticsLanguage')}: ${navigator.language}`,
    `${t('diagnosticsTheme')}: ${morow.themeId}`,
    `${t('diagnosticsIcon')}: ${morow.iconId}`,
    `${t('diagnosticsUserAgent')}: ${navigator.userAgent}`,
  ].join('\n');
}

export default memo(MorowToolModal);