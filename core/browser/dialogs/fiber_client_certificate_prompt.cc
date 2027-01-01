#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "base/functional/bind.h"
#include "base/memory/scoped_refptr.h"
#include "base/memory/weak_ptr.h"
#include "base/strings/utf_string_conversions.h"
#include "base/task/bind_post_task.h"
#include "chrome/browser/ssl/ssl_client_auth_observer.h"
#include "chrome/grit/generated_resources.h"
#include "content/public/browser/client_certificate_delegate.h"
#include "content/public/browser/web_contents.h"
#include "fiber/browser/dialogs/tab_prompt.h"
#include "fiber/browser/hooks/page_dialogs.h"
#include "net/cert/x509_certificate.h"
#include "net/ssl/client_cert_identity.h"
#include "net/ssl/ssl_cert_request_info.h"
#include "net/ssl/ssl_private_key.h"
#include "ui/base/l10n/l10n_util.h"
#include "ui/strings/grit/ui_strings.h"

namespace fiber {

namespace {

enum ButtonID {
  kSend,
  kCancel,
};

PromptContent ContentForPrompt(const net::SSLCertRequestInfo& request,
                               const net::ClientCertIdentityList& identities) {
  const std::u16string site =
      base::UTF8ToUTF16(request.host_and_port.ToString());
  PromptContent content = {
      .topic = PromptTopic::kSignIn,
      .title = l10n_util::GetStringUTF16(IDS_CLIENT_CERT_DIALOG_TITLE),
      .message = l10n_util::GetStringFUTF16(IDS_CLIENT_CERT_DIALOG_TEXT, site),
      .buttons =
          {
              {kCancel, l10n_util::GetStringUTF16(IDS_APP_CANCEL),
               PromptButton::Role::kCancel},
              // It tells the site who the user is.
              {kSend, l10n_util::GetStringUTF16(IDS_APP_OK),
               PromptButton::Role::kConfirm},
          },
  };
  for (const auto& identity : identities) {
    const net::X509Certificate& certificate = *identity->certificate();
    content.choices.push_back({
        .text = base::UTF8ToUTF16(certificate.subject().GetDisplayName()),
        .detail = base::UTF8ToUTF16(certificate.issuer().GetDisplayName()),
    });
  }
  return content;
}

// Owns itself, until the request has its answer.
class ClientCertificatePrompt : public SSLClientAuthObserver {
 public:
  ClientCertificatePrompt(
      content::WebContents* web_contents,
      net::SSLCertRequestInfo* request,
      net::ClientCertIdentityList identities,
      std::unique_ptr<content::ClientCertificateDelegate> delegate)
      : SSLClientAuthObserver(web_contents->GetBrowserContext(),
                              request,
                              std::move(delegate)),
        identities_(std::move(identities)) {
    StartObserving();
    ui_ = TabPrompt::Show(web_contents, ContentForPrompt(*request, identities_),
                          base::BindOnce(&ClientCertificatePrompt::OnEnded,
                                         base::Unretained(this)));
  }

  // Posts, since answering the request runs this too, from within
  // CertificateSelected().
  base::OnceClosure GetCancellationCallback() {
    return base::BindPostTaskToCurrentDefault(base::BindOnce(
        &ClientCertificatePrompt::Abort, weak_factory_.GetWeakPtr()));
  }

 private:
  ~ClientCertificatePrompt() override = default;

  // SSLClientAuthObserver: another tab's prompt answered for this one too.
  void OnCertSelectedByNotification() override { delete this; }

  void Abort() {
    CancelCertificateSelection();
    delete this;
  }

  void OnEnded(std::optional<int> button_id) {
    if (!button_id) {
      Abort();
      return;
    }
    const std::optional<size_t> choice = ui_->prompt().GetChoice();
    if (button_id != kSend || !choice || *choice >= identities_.size()) {
      // As Chrome's dialog does, goes on without one, which is remembered for
      // the site.
      CertificateSelected(nullptr, nullptr);
      delete this;
      return;
    }
    // Getting the key can take a while, as macOS may ask the user for it.
    StopObserving();
    ui_.reset();
    net::ClientCertIdentity& identity = *identities_[*choice];
    identity.AcquirePrivateKey(base::BindOnce(
        &ClientCertificatePrompt::OnPrivateKey, weak_factory_.GetWeakPtr(),
        base::WrapRefCounted(identity.certificate())));
  }

  void OnPrivateKey(scoped_refptr<net::X509Certificate> certificate,
                    scoped_refptr<net::SSLPrivateKey> key) {
    CertificateSelected(certificate.get(), key.get());
    delete this;
  }

  const net::ClientCertIdentityList identities_;
  std::unique_ptr<TabPrompt> ui_;
  base::WeakPtrFactory<ClientCertificatePrompt> weak_factory_{this};
};

}  // namespace

base::OnceClosure ShowClientCertificatePrompt(
    content::WebContents* web_contents,
    net::SSLCertRequestInfo* request,
    std::vector<std::unique_ptr<net::ClientCertIdentity>> identities,
    std::unique_ptr<content::ClientCertificateDelegate> delegate) {
  auto* prompt = new ClientCertificatePrompt(
      web_contents, request, std::move(identities), std::move(delegate));
  return prompt->GetCancellationCallback();
}

}  // namespace fiber
