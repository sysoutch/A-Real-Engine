using System;
using UnityEngine;

public class Pickup : MonoBehaviour
{
    public static event Action<int> OnCollected;

    [SerializeField] int value = 1;
    [SerializeField] float spinSpeed = 90f;
    [SerializeField] GameObject effect;

    void Update()
    {
        transform.Rotate(Vector3.up, spinSpeed * Time.deltaTime, Space.World);
    }

    void OnTriggerEnter(Collider other)
    {
        if (!other.CompareTag("Player")) return;

        PlayerController player = other.GetComponent<PlayerController>();
        if (player != null)
            player.AddScore(value);
        OnCollected?.Invoke(value);
        if (effect != null)
        {
            GameObject made = Instantiate(effect, transform.position, Quaternion.identity);
            Destroy(made, 0.5f);
        }
        Destroy(gameObject);
    }

    void OnDestroy()
    {
        Debug.Log("Pickup gone");
    }
}
