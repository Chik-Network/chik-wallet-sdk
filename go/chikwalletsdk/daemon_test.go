package chikwalletsdk_test

import (
	"strings"
	"testing"

	sdk "github.com/Chik-Network/chik-wallet-sdk/go/chikwalletsdk"
)

func TestDaemonClientRejectsInvalidTimeout(t *testing.T) {
	connector := must(sdk.NewConnector(must(sdk.CertificateGenerate())))

	_, err := sdk.DaemonClientConnect("wss://127.0.0.1:1", connector, -1)
	if err == nil || !strings.Contains(err.Error(), "Invalid timeout") {
		t.Fatalf("expected an invalid timeout error, got %v", err)
	}
}
