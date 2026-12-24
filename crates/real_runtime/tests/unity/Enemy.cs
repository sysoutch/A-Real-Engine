using UnityEngine;

public class Enemy : MonoBehaviour
{
    private int health = 100;

    private void Awake() => Debug.Log("Enemy awake");

    public void Init(int newHealth)
    {
        health = newHealth;
        InvokeRepeating(nameof(Hurt), 0.25f, 0.25f);
    }

    private void Start()
    {
        Debug.Log($"{name} has {health} and {GameObject.FindGameObjectsWithTag("Enemy").Length} are there");
    }

    private void Hurt()
    {
        health--;
        if (health <= 0)
        {
            CancelInvoke();
            Destroy(gameObject);
        }
    }
}
